//! Historial de escaneos: guarda el último de cada carpeta y lo compara con el nuevo, y la
//! evolución de su total escaneo a escaneo (E8).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::Local;
use gpui_kit::{AppContext as _, Context};
use midiskscope_scanner::{clear_history, Comparison, HistoryPoint, Snapshot, Timeline};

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
            let timeline = record_point(&dir, &root, previous.as_ref(), &current);
            let history = previous.map(|previous| ScanHistory {
                comparison: Comparison::new(&previous, &current, CHANGES),
                previous: Arc::new(previous),
            });
            (history, timeline)
        });
        cx.spawn(async move |this, cx| {
            let (history, timeline) = work.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(scan) = this.scan.as_mut().filter(|scan| scan.id == id) {
                    scan.history = history;
                    scan.timeline = Arc::new(timeline);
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
            scan.timeline = Arc::default();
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

/// Añade el escaneo `current` a la evolución de su carpeta y la guarda. Con un historial de
/// antes de la evolución, empieza por el escaneo anterior. Devuelve los puntos.
fn record_point(
    dir: &Path,
    root: &Path,
    previous: Option<&Snapshot>,
    current: &Snapshot,
) -> Vec<HistoryPoint> {
    let mut timeline = Timeline::load(dir, root).unwrap_or_else(|error| {
        tracing::warn!(
            "no se pudo leer la evolución de {}: {error}",
            root.display()
        );
        Timeline::new(root)
    });
    let point = |snapshot: &Snapshot| HistoryPoint {
        taken_at: snapshot.taken_at,
        size: snapshot.size,
        files: snapshot.files,
    };
    if timeline.points.is_empty() {
        if let Some(previous) = previous {
            timeline.push(point(previous));
        }
    }
    timeline.push(point(current));
    if let Err(error) = timeline.save(dir) {
        tracing::warn!(
            "no se pudo guardar la evolución de {}: {error}",
            root.display()
        );
    }
    timeline.points
}

#[cfg(test)]
mod tests;
