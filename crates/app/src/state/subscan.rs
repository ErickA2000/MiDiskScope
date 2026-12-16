//! Reescaneo de una sola carpeta del árbol (MEJORAS D3).

use std::time::Instant;

use chrono::Local;
use gpui_kit::{AppContext as _, Context};
use midiskscope_core::CancelToken;
use midiskscope_scanner::{rescan, NodeId, Outcome, ScanEvent, ScanProgress};

use super::{AppState, ScanStatus, StateEvent};
use crate::settings::Settings;

/// Reescaneo de una carpeta en curso.
pub struct Subscan {
    /// La carpeta que se vuelve a recorrer.
    pub folder: NodeId,
    pub progress: ScanProgress,
    started: Instant,
    pub(super) cancel: CancelToken,
    id: u64,
}

impl Subscan {
    /// Progreso con el tiempo al instante, aunque el escáner esté esperando al disco.
    pub fn live_progress(&self) -> ScanProgress {
        ScanProgress {
            elapsed: self.started.elapsed(),
            ..self.progress
        }
    }
}

impl AppState {
    /// Si se puede volver a recorrer `folder`: hay un escaneo terminado, `folder` sigue en el
    /// árbol y es una carpeta, y nada más está tocando el árbol.
    pub fn can_rescan_folder(&self, folder: NodeId) -> bool {
        let Some(scan) = self.scan.as_ref() else {
            return false;
        };
        let alive_dir = {
            let tree = scan.tree.read();
            !tree.is_removed(folder) && tree.node(folder).is_dir()
        };
        scan.status == ScanStatus::Completed && alive_dir && self.can_delete()
    }

    /// Vuelve a recorrer solo `folder` y sustituye lo que había de ella en el árbol. No toca el
    /// historial, que solo guarda escaneos completos.
    pub fn rescan_folder(&mut self, folder: NodeId, cx: &mut Context<Self>) {
        if !self.can_rescan_folder(folder) {
            return;
        }
        self.next_scan += 1;
        let id = self.next_scan;
        let cancel = CancelToken::new();
        let Some(scan) = self.scan.as_mut() else {
            return;
        };
        let tree = scan.tree.clone();
        scan.subscan = Some(Subscan {
            folder,
            progress: ScanProgress::default(),
            started: Instant::now(),
            cancel: cancel.clone(),
            id,
        });
        self.data_changed(cx);

        let options = Settings::get(cx).scan_options();
        let (events, received) = flume::unbounded();
        cx.background_spawn(async move {
            rescan(&tree, folder, &options, &cancel, &events);
        })
        .detach();
        cx.spawn(async move |this, cx| {
            while let Ok(event) = received.recv_async().await {
                if this
                    .update(cx, |this, cx| this.apply_subscan(id, event, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    fn apply_subscan(&mut self, id: u64, event: ScanEvent, cx: &mut Context<Self>) {
        let Some(scan) = self.scan.as_mut() else {
            return;
        };
        let Some(subscan) = scan.subscan.as_mut().filter(|subscan| subscan.id == id) else {
            return; // de un escaneo ya sustituido
        };
        match event {
            ScanEvent::Progress(progress) => subscan.progress = progress,
            ScanEvent::Finished {
                outcome,
                progress,
                insights,
                ..
            } => {
                let folder = subscan.folder;
                scan.subscan = None;
                match outcome {
                    Outcome::Completed => {
                        scan.progress = progress;
                        scan.insights = insights;
                        scan.finished_at = Some(Local::now());
                        // Lo que había dentro de la carpeta ya no existe.
                        scan.drop_removed();
                        scan.expanded.insert(folder);
                        self.refresh_drives(cx);
                    }
                    Outcome::Cancelled => {}
                    Outcome::Failed(message) => {
                        let path = scan.tree.read().path(folder);
                        cx.emit(StateEvent::ScanFailed(path, message));
                    }
                }
            }
        }
        self.data_changed(cx);
    }
}

#[cfg(test)]
mod tests;
