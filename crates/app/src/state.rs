//! Estado compartido por las vistas: unidades, escaneo en curso y borrados.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use chrono::{DateTime, Local};
use gpui_kit::{AppContext as _, Context, EventEmitter};
use midiskscope_cleaner::{CleanItem, CleanPlan, CleanReport, DeleteMode};
use midiskscope_core::{CancelToken, ProtectedPaths};
use midiskscope_docker::DockerReport;
use midiskscope_scanner::{
    list_drives, scan, Drive, FastFallback, HistoryPoint, Insights, NodeId, Outcome, ScanEvent,
    ScanProgress, SharedTree, Tree,
};

use crate::settings::Settings;
use crate::views::View;

mod apps;
mod clean;
mod docker;
mod duplicates;
mod export;
mod history;
mod node;
mod subscan;

#[cfg(test)]
pub(crate) use apps::fake::{app as fake_app, apps as fake_apps, FakeInventory};
pub use apps::AppsState;
pub use clean::CleanState;
#[cfg(test)]
pub(crate) use docker::fake::{snapshot as fake_snapshot, FakeEngine};
pub use docker::DockerState;
pub use duplicates::{DuplicatesState, MIN_DUPLICATE_SIZE};
pub use export::{Export, ExportFormat};
pub use history::ScanHistory;
#[cfg(test)]
pub(crate) use node::fake::{projects as fake_projects, tools as fake_tools, FakeToolchain};
pub use node::{CacheCleaned, NodeState};
pub use subscan::Subscan;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScanStatus {
    Running,
    Completed,
    Cancelled,
    Failed(String),
}

/// Un escaneo y lo que el usuario está mirando de él.
pub struct Scan {
    pub root: PathBuf,
    pub tree: SharedTree,
    pub status: ScanStatus,
    pub progress: ScanProgress,
    pub insights: Insights,
    pub finished_at: Option<DateTime<Local>>,
    /// Carpeta que muestra el treemap.
    pub current: NodeId,
    /// Elemento seleccionado, el mismo en árbol, treemap y detalle.
    pub selected: NodeId,
    pub expanded: HashSet<NodeId>,
    /// Comparación con el escaneo anterior de la misma carpeta, si se guardó.
    pub history: Option<ScanHistory>,
    /// Totales de los escaneos de la misma carpeta, del más antiguo a este (E8).
    pub timeline: Arc<Vec<HistoryPoint>>,
    /// Por qué el escaneo rápido de NTFS, si se pidió, hizo el recorrido normal.
    pub fast_fallback: Option<FastFallback>,
    /// Reescaneo de una carpeta en curso (D3).
    pub subscan: Option<Subscan>,
    started: Instant,
    cancel: CancelToken,
    id: u64,
}

impl Scan {
    pub fn is_running(&self) -> bool {
        self.status == ScanStatus::Running
    }

    /// Progreso con el tiempo al instante, aunque el escáner esté esperando al disco.
    pub fn live_progress(&self) -> ScanProgress {
        let mut progress = self.progress;
        if self.is_running() {
            progress.elapsed = self.started.elapsed();
        }
        progress
    }

    fn select(&mut self, id: NodeId) {
        self.selected = id;
        let tree = self.tree.read();
        let parent = tree.node(id).parent();
        self.expanded
            .extend(parent.into_iter().flat_map(|p| tree.ancestors(p)));
        // Lo seleccionado debe verse en el treemap.
        if id != self.current && !tree.ancestors(id).any(|a| a == self.current) {
            self.current = parent.unwrap_or(NodeId::ROOT);
        }
    }

    fn enter(&mut self, id: NodeId) {
        let target = {
            let tree = self.tree.read();
            let node = tree.node(id);
            if node.is_dir() {
                id
            } else {
                node.parent().unwrap_or(NodeId::ROOT)
            }
        };
        self.current = target;
        self.select(id);
        self.expanded.insert(target);
    }

    fn go_up(&mut self) {
        let parent = self.tree.read().node(self.current).parent();
        if let Some(parent) = parent {
            let previous = std::mem::replace(&mut self.current, parent);
            self.select(previous);
        }
    }

    /// Olvida lo que ya no está en el árbol.
    fn drop_removed(&mut self) {
        let tree = self.tree.read();
        let nearest = |id| {
            tree.ancestors(id)
                .find(|a| !tree.is_removed(*a))
                .unwrap_or(NodeId::ROOT)
        };
        self.selected = nearest(self.selected);
        self.current = nearest(self.current);
        self.expanded.retain(|id| !tree.is_removed(*id));
    }
}

pub struct Deleting {
    pub count: usize,
    pub mode: DeleteMode,
    cancel: CancelToken,
}

pub enum StateEvent {
    Navigate(View),
    ScanFailed(PathBuf, String),
    Deleted(CleanReport, DeleteMode),
    /// Terminó una limpieza; el resultado está en [`CleanState::result`].
    Cleaned,
    DockerRemoved(DockerReport),
    NodeCacheCleaned(CacheCleaned),
    /// No se pudo abrir el desinstalador de la aplicación: nombre y error.
    UninstallerFailed(String, String),
}

pub struct AppState {
    pub home: PathBuf,
    /// `None` hasta que se leen por primera vez.
    pub drives: Option<Vec<Drive>>,
    pub scan: Option<Scan>,
    pub deleting: Option<Deleting>,
    pub clean: CleanState,
    pub docker: DockerState,
    pub node: NodeState,
    pub apps: AppsState,
    pub duplicates: DuplicatesState,
    /// Bytes borrados definitivamente en esta sesión.
    pub freed: u64,
    protected: ProtectedPaths,
    /// Carpeta del historial de escaneos; `None` en los tests, salvo que la fijen.
    pub(crate) history_dir: Option<std::path::PathBuf>,
    /// Cambia cada vez que cambian los datos del árbol.
    revision: u64,
    next_scan: u64,
}

impl EventEmitter<StateEvent> for AppState {}

impl AppState {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let home = std::env::home_dir().unwrap_or_else(|| PathBuf::from("/"));
        let settings = Settings::get(cx);
        let mut this = Self {
            node: NodeState::new(home.clone(), settings.programs()),
            home,
            drives: None,
            scan: None,
            deleting: None,
            clean: CleanState::default(),
            docker: DockerState::new(settings.docker_host.clone()),
            apps: AppsState::default(),
            duplicates: DuplicatesState::default(),
            freed: 0,
            protected: ProtectedPaths::for_this_system(),
            history_dir: history::history_dir(),
            revision: 0,
            next_scan: 0,
        };
        this.refresh_drives(cx);
        this.detect_docker(cx);
        this.detect_node(cx);
        this
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn is_scanning(&self) -> bool {
        self.scan
            .as_ref()
            .is_some_and(|scan| scan.is_running() || scan.subscan.is_some())
    }

    fn data_changed(&mut self, cx: &mut Context<Self>) {
        self.revision += 1;
        cx.notify();
    }

    /// Puede tardar si hay unidades de red: nunca en el hilo de la interfaz.
    fn refresh_drives(&mut self, cx: &mut Context<Self>) {
        let drives = cx.background_spawn(async { list_drives() });
        cx.spawn(async move |this, cx| {
            let drives = drives.await;
            let _ = this.update(cx, |this, cx| {
                this.drives = Some(drives);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn start_scan(&mut self, root: PathBuf, cx: &mut Context<Self>) {
        // Durante un borrado el árbol actual se va a modificar al terminar.
        if self.deleting.is_some() || self.clean.running.is_some() {
            return;
        }
        self.discard_scan(cx);
        self.next_scan += 1;
        let id = self.next_scan;
        let tree = SharedTree::new(Tree::new(root.clone()));
        let cancel = CancelToken::new();
        let (events, received) = flume::unbounded();
        self.duplicates.clear();
        self.scan = Some(Scan {
            root,
            tree: tree.clone(),
            status: ScanStatus::Running,
            progress: ScanProgress::default(),
            insights: Insights::default(),
            finished_at: None,
            current: NodeId::ROOT,
            selected: NodeId::ROOT,
            expanded: HashSet::from([NodeId::ROOT]),
            history: None,
            timeline: Arc::default(),
            fast_fallback: None,
            subscan: None,
            started: Instant::now(),
            cancel: cancel.clone(),
            id,
        });
        self.data_changed(cx);

        let options = Settings::get(cx).scan_options();
        cx.background_spawn(async move {
            scan(&tree, &options, &cancel, &events);
        })
        .detach();
        cx.spawn(async move |this, cx| {
            while let Ok(event) = received.recv_async().await {
                let updated = this.update(cx, |this, cx| this.apply(id, event, cx));
                if updated.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn rescan(&mut self, cx: &mut Context<Self>) {
        if let Some(root) = self.scan.as_ref().map(|scan| scan.root.clone()) {
            self.start_scan(root, cx);
        }
    }

    fn discard_scan(&mut self, cx: &mut Context<Self>) {
        if let Some(scan) = self.scan.take() {
            scan.cancel.cancel();
            if let Some(subscan) = &scan.subscan {
                subscan.cancel.cancel();
            }
            // Liberar millones de nodos tarda: fuera del hilo de la interfaz.
            cx.background_spawn(async move { drop(scan) }).detach();
        }
    }

    /// Cancela la tarea en curso, primero las que borran.
    pub fn cancel_task(&mut self) {
        if let Some(deleting) = &self.deleting {
            deleting.cancel.cancel();
        } else if let Some(running) = &self.clean.running {
            running.cancel();
        } else if let Some(removing) = &self.docker.removing {
            removing.cancel();
        } else if let Some(subscan) = self.scan.as_ref().and_then(|scan| scan.subscan.as_ref()) {
            subscan.cancel.cancel();
        } else if let Some(scan) = self.scan.as_ref().filter(|scan| scan.is_running()) {
            scan.cancel.cancel();
        } else if let Some(analysis) = &self.clean.analyzing {
            analysis.cancel();
        } else if let Some(loading) = &self.docker.loading {
            loading.cancel();
        } else if let Some(search) = &self.node.search {
            search.cancel();
        } else if let Some(inspecting) = &self.node.inspecting {
            inspecting.cancel();
        } else if let Some(loading) = &self.apps.loading {
            loading.cancel();
        } else if let Some(search) = &self.duplicates.search {
            search.cancel.cancel();
        }
    }

    fn apply(&mut self, id: u64, event: ScanEvent, cx: &mut Context<Self>) {
        let Some(scan) = self.scan.as_mut().filter(|scan| scan.id == id) else {
            return; // de un escaneo ya sustituido
        };
        match event {
            ScanEvent::Progress(progress) => scan.progress = progress,
            ScanEvent::Finished {
                outcome,
                progress,
                insights,
                fast_fallback,
            } => {
                scan.fast_fallback = fast_fallback;
                scan.progress = progress;
                scan.insights = insights;
                scan.finished_at = Some(Local::now());
                let completed = outcome == Outcome::Completed;
                scan.status = match outcome {
                    Outcome::Completed => ScanStatus::Completed,
                    Outcome::Cancelled => ScanStatus::Cancelled,
                    Outcome::Failed(message) => {
                        cx.emit(StateEvent::ScanFailed(scan.root.clone(), message.clone()));
                        ScanStatus::Failed(message)
                    }
                };
                self.refresh_drives(cx);
                if completed {
                    self.record_history(id, cx);
                }
            }
        }
        self.data_changed(cx);
    }

    fn update_scan(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Scan)) {
        if let Some(scan) = &mut self.scan {
            f(scan);
            cx.notify();
        }
    }

    pub fn select(&mut self, id: NodeId, cx: &mut Context<Self>) {
        self.update_scan(cx, |scan| scan.select(id));
    }

    /// Muestra una carpeta en el treemap; de un archivo, la carpeta que lo contiene.
    pub fn enter(&mut self, id: NodeId, cx: &mut Context<Self>) {
        self.update_scan(cx, |scan| scan.enter(id));
    }

    pub fn go_up(&mut self, cx: &mut Context<Self>) {
        self.update_scan(cx, Scan::go_up);
    }

    pub fn set_expanded(&mut self, id: NodeId, expanded: bool, cx: &mut Context<Self>) {
        self.update_scan(cx, |scan| {
            if expanded {
                scan.expanded.insert(id);
            } else {
                scan.expanded.remove(&id);
            }
        });
    }

    pub fn protected(&self) -> &ProtectedPaths {
        &self.protected
    }

    pub fn is_protected(&self, path: &Path) -> bool {
        self.protected.is_protected(path)
    }

    /// Se puede borrar si el árbol no está cambiando por otro motivo.
    pub fn can_delete(&self) -> bool {
        self.deleting.is_none() && self.clean.running.is_none() && !self.is_scanning()
    }

    /// Plan de borrado de un nodo. `None` si ahora no se puede borrar.
    pub fn preview(&self, id: NodeId) -> Option<CleanPlan> {
        let scan = self.scan.as_ref().filter(|_| self.can_delete())?;
        let tree = scan.tree.read();
        let item = CleanItem {
            path: tree.path(id),
            size: tree.node(id).size,
        };
        (id != NodeId::ROOT).then(|| midiskscope_cleaner::preview(vec![item], &self.protected))
    }

    /// Ejecuta un plan ya confirmado por el usuario.
    pub fn delete(&mut self, plan: CleanPlan, mode: DeleteMode, cx: &mut Context<Self>) {
        if !self.can_delete() || plan.items.is_empty() {
            return;
        }
        let cancel = CancelToken::new();
        self.deleting = Some(Deleting {
            count: plan.items.len(),
            mode,
            cancel: cancel.clone(),
        });
        cx.notify();

        let tree = self.scan.as_ref().map(|scan| scan.tree.clone());
        let work = cx.background_spawn(async move {
            // Los puntos de montaje pueden haber cambiado desde que se abrió la aplicación.
            let protected = ProtectedPaths::for_this_system();
            let report = midiskscope_cleaner::execute(plan, mode, &protected, &cancel);
            let removed = report.done.iter().map(|item| &item.path);
            let insights = tree.map(|tree| forget(&tree, removed));
            (report, insights)
        });
        cx.spawn(async move |this, cx| {
            let (report, insights) = work.await;
            let _ = this.update(cx, |this, cx| {
                this.deleting = None;
                this.apply_removed(insights);
                this.forget_node_modules(&report);
                this.forget_duplicates(&report);
                if mode == DeleteMode::Permanent {
                    this.freed += report.done_size();
                }
                this.refresh_drives(cx);
                this.data_changed(cx);
                cx.emit(StateEvent::Deleted(report, mode));
            });
        })
        .detach();
    }

    fn apply_removed(&mut self, insights: Option<Insights>) {
        if let (Some(scan), Some(insights)) = (&mut self.scan, insights) {
            scan.insights = insights;
            scan.drop_removed();
        }
    }
}

/// Quita del árbol lo que ya se ha borrado del disco.
fn forget<'a>(tree: &SharedTree, removed: impl Iterator<Item = &'a PathBuf>) -> Insights {
    let mut tree = tree.write();
    for path in removed {
        if let Some(id) = tree.find(path) {
            tree.remove(id);
        }
    }
    tree.refresh_dir_categories();
    Insights::new(&tree, Local::now().timestamp())
}

#[cfg(test)]
mod tests;
