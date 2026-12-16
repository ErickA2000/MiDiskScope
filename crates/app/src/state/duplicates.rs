//! Archivos duplicados (MEJORAS E1): búsqueda sobre el último escaneo, selección y plan de
//! borrado. Se conserva siempre al menos una copia de cada grupo y el borrado pasa por
//! `midiskscope-cleaner` (`AppState::delete`).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{AppContext as _, Context};
use midiskscope_cleaner::{CleanItem, CleanPlan, CleanReport};
use midiskscope_core::CancelToken;
use midiskscope_scanner::{candidates, find_duplicates, DuplicateGroup};

use super::AppState;

/// Los archivos más pequeños no se comparan: recuperan poco y son muchísimos.
pub const MIN_DUPLICATE_SIZE: u64 = 1024 * 1024;
/// Cada cuánto se repinta el progreso.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);

/// Una búsqueda en curso: archivos leídos de los candidatos.
pub struct DuplicateSearch {
    pub cancel: CancelToken,
    id: u64,
    done: Arc<AtomicUsize>,
    total: Arc<AtomicUsize>,
}

impl DuplicateSearch {
    /// `(leídos, total)`. El total es 0 mientras se agrupan los candidatos.
    pub fn progress(&self) -> (usize, usize) {
        let load = |n: &AtomicUsize| n.load(Ordering::Relaxed);
        (load(&self.done), load(&self.total))
    }
}

#[derive(Default)]
pub struct DuplicatesState {
    /// `None` si aún no se ha buscado en este escaneo.
    pub groups: Option<Arc<Vec<DuplicateGroup>>>,
    pub search: Option<DuplicateSearch>,
    /// Revisión del árbol de la que salen los grupos: si cambia, pueden estar desfasados.
    pub revision: u64,
    selected: HashSet<PathBuf>,
    /// Número de la última búsqueda pedida.
    next_id: u64,
}

impl DuplicatesState {
    pub fn is_selected(&self, path: &Path) -> bool {
        self.selected.contains(path)
    }

    pub fn selected_count(&self) -> usize {
        self.selected.len()
    }

    /// Lo que ocupan los marcados.
    pub fn selected_size(&self) -> u64 {
        self.groups
            .iter()
            .flat_map(|groups| groups.iter())
            .fold(0, |sum, group| {
                let marked = group.files.iter().filter(|f| self.is_selected(&f.path));
                sum + group.size * marked.count() as u64
            })
    }

    /// Lo que se liberaría dejando una copia de cada grupo.
    pub fn reclaimable(&self) -> u64 {
        let groups = self.groups.iter().flat_map(|groups| groups.iter());
        groups.map(DuplicateGroup::reclaimable).sum()
    }

    /// `false` si marcar `path` dejaría su grupo sin ninguna copia.
    pub fn can_select(&self, path: &Path) -> bool {
        let groups = self.groups.iter().flat_map(|groups| groups.iter());
        let mut owner = groups.filter(|g| g.files.iter().any(|f| f.path == path));
        owner.next().is_some_and(|group| {
            let others = group.files.iter().filter(|f| f.path != path);
            others.into_iter().any(|f| !self.is_selected(&f.path))
        })
    }

    /// Olvida los resultados: de otro escaneo o de un árbol que cambió.
    pub fn clear(&mut self) {
        if let Some(search) = self.search.take() {
            search.cancel.cancel();
        }
        self.groups = None;
        self.selected.clear();
    }

    /// Quita lo borrado de los grupos; los que se quedan con una sola copia desaparecen.
    fn forget(&mut self, removed: &HashSet<&Path>) {
        let Some(groups) = &self.groups else {
            return;
        };
        let groups = groups.iter().filter_map(|group| {
            let mut group = group.clone();
            group
                .files
                .retain(|file| !removed.contains(file.path.as_path()));
            (group.files.len() > 1).then_some(group)
        });
        self.groups = Some(Arc::new(groups.collect()));
        self.selected
            .retain(|path| !removed.contains(path.as_path()));
    }
}

impl AppState {
    /// Hay un escaneo terminado y no se está buscando ya.
    pub fn can_find_duplicates(&self) -> bool {
        self.scan.as_ref().is_some_and(|scan| !scan.is_running())
            && !self.is_scanning()
            && self.duplicates.search.is_none()
    }

    /// Busca duplicados en el último escaneo, en segundo plano. Solo lee.
    pub fn find_duplicates(&mut self, cx: &mut Context<Self>) {
        if !self.can_find_duplicates() {
            return;
        }
        let Some(tree) = self.scan.as_ref().map(|scan| scan.tree.clone()) else {
            return;
        };
        self.duplicates.clear();
        self.duplicates.next_id += 1;
        let id = self.duplicates.next_id;
        let cancel = CancelToken::new();
        let (done, total) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        self.duplicates.search = Some(DuplicateSearch {
            id,
            cancel: cancel.clone(),
            done: done.clone(),
            total: total.clone(),
        });
        let revision = self.revision;
        cx.notify();
        let work = cx.background_spawn({
            async move {
                let candidates = candidates(&tree.read(), MIN_DUPLICATE_SIZE);
                total.store(
                    candidates.iter().map(|c| c.files.len()).sum(),
                    Ordering::Relaxed,
                );
                find_duplicates(candidates, &cancel, &mut |progress| {
                    done.store(progress.done, Ordering::Relaxed);
                })
            }
        });
        // Repinta el progreso mientras dura.
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(PROGRESS_INTERVAL).await;
            let running = this.update(cx, |this, cx| {
                cx.notify();
                this.duplicates.search.as_ref().is_some_and(|s| s.id == id)
            });
            if !matches!(running, Ok(true)) {
                break;
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let groups = work.await;
            let _ = this.update(cx, |this, cx| {
                // Otra búsqueda o un escaneo nuevo la sustituyó.
                if this.duplicates.search.as_ref().is_none_or(|s| s.id != id) {
                    return;
                }
                this.duplicates.search = None;
                if let Some(groups) = groups {
                    this.duplicates.groups = Some(Arc::new(groups));
                    this.duplicates.revision = revision;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn set_duplicate_selected(
        &mut self,
        path: PathBuf,
        selected: bool,
        cx: &mut Context<Self>,
    ) {
        let duplicates = &mut self.duplicates;
        if !selected {
            duplicates.selected.remove(&path);
        } else if duplicates.can_select(&path) {
            duplicates.selected.insert(path);
        }
        cx.notify();
    }

    /// Marca todas las copias menos una por grupo: se conserva la más antigua (y, a igual fecha,
    /// la de ruta más corta), que suele ser la original.
    pub fn select_duplicate_copies(&mut self, cx: &mut Context<Self>) {
        let duplicates = &mut self.duplicates;
        let Some(groups) = duplicates.groups.clone() else {
            return;
        };
        duplicates.selected.clear();
        for group in groups.iter() {
            let keep = group.files.iter().min_by(|a, b| {
                let length = |p: &Path| p.as_os_str().len();
                (a.modified.cmp(&b.modified))
                    .then_with(|| length(&a.path).cmp(&length(&b.path)))
                    .then_with(|| a.path.cmp(&b.path))
            });
            let keep = keep.map(|file| file.path.clone());
            let copies = group
                .files
                .iter()
                .filter(|f| Some(&f.path) != keep.as_ref());
            duplicates.selected.extend(copies.map(|f| f.path.clone()));
        }
        cx.notify();
    }

    pub fn clear_duplicate_selection(&mut self, cx: &mut Context<Self>) {
        self.duplicates.selected.clear();
        cx.notify();
    }

    /// Plan para borrar lo marcado. Nunca incluye todas las copias de un grupo.
    pub fn duplicates_plan(&self) -> CleanPlan {
        let duplicates = &self.duplicates;
        let groups = duplicates.groups.iter().flat_map(|groups| groups.iter());
        let items = groups.flat_map(|group| {
            let mut marked: Vec<_> = (group.files.iter())
                .filter(|f| duplicates.is_selected(&f.path))
                .collect();
            if marked.len() == group.files.len() {
                marked.pop();
            }
            marked.into_iter().map(|file| CleanItem {
                path: file.path.clone(),
                size: group.size,
            })
        });
        midiskscope_cleaner::preview(items.collect(), self.protected())
    }

    /// Tras un borrado: lo borrado ya no es un duplicado. Si los grupos estaban al día, lo
    /// siguen estando.
    pub(super) fn forget_duplicates(&mut self, report: &CleanReport) {
        let removed: HashSet<&Path> = report.done.iter().map(|i| i.path.as_path()).collect();
        let current = self.duplicates.revision == self.revision;
        self.duplicates.forget(&removed);
        if current {
            // `data_changed` sube la revisión justo después.
            self.duplicates.revision = self.revision + 1;
        }
    }
}

#[cfg(test)]
mod tests;
