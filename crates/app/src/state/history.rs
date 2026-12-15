//! Historial de escaneos: guarda el último de cada carpeta y lo compara con el nuevo.

use std::path::PathBuf;
use std::sync::Arc;

use chrono::Local;
use gpui_kit::{AppContext as _, Context};
use midiskscope_scanner::{clear_history, Comparison, Snapshot};

use super::AppState;
use crate::settings::Settings;

/// Carpetas que más cambiaron que se muestran en la comparación.
const CHANGES: usize = 8;

/// El escaneo anterior de la misma carpeta y en qué se diferencia del actual.
#[derive(Clone, Debug)]
pub struct ScanHistory {
    pub previous: Arc<Snapshot>,
    pub comparison: Comparison,
}

/// Carpeta del historial, junto al registro. Los tests nunca usan la del equipo.
pub fn history_dir() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    Some(dirs::data_local_dir()?.join("midiskscope/history"))
}

impl AppState {
    /// Al terminar un escaneo completo: lee el anterior de la misma carpeta, guarda este en su
    /// lugar y calcula las diferencias. No hace nada si el historial está desactivado.
    pub(super) fn record_history(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(dir) = self.history_dir.clone() else {
            return;
        };
        if !Settings::get(cx).keep_history {
            return;
        }
        let Some(scan) = self.scan.as_ref().filter(|scan| scan.id == id) else {
            return;
        };
        let (tree, root) = (scan.tree.clone(), scan.root.clone());
        let work = cx.background_spawn(async move {
            let previous = Snapshot::load(&dir, &root).unwrap_or_else(|error| {
                tracing::warn!(
                    "no se pudo leer el historial de {}: {error}",
                    root.display()
                );
                None
            });
            let current = Snapshot::from_tree(&tree.read(), Local::now().timestamp());
            if let Err(error) = current.save(&dir) {
                tracing::warn!(
                    "no se pudo guardar el historial de {}: {error}",
                    root.display()
                );
            }
            previous.map(|previous| ScanHistory {
                comparison: Comparison::new(&previous, &current, CHANGES),
                previous: Arc::new(previous),
            })
        });
        cx.spawn(async move |this, cx| {
            let history = work.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(scan) = this.scan.as_mut().filter(|scan| scan.id == id) {
                    scan.history = history;
                    this.data_changed(cx);
                }
            });
        })
        .detach();
    }

    /// Activa o desactiva el historial. Al desactivarlo se borra lo guardado.
    pub fn set_keep_history(&mut self, keep: bool, cx: &mut Context<Self>) {
        Settings::update(cx, |settings| settings.keep_history = keep);
        if keep {
            return;
        }
        if let Some(scan) = &mut self.scan {
            scan.history = None;
        }
        if let Some(dir) = self.history_dir.clone() {
            cx.background_spawn(async move {
                if let Err(error) = clear_history(&dir) {
                    tracing::warn!("no se pudo borrar el historial: {error}");
                }
            })
            .detach();
        }
        self.data_changed(cx);
    }
}

#[cfg(test)]
mod tests;
