//! Node: herramientas, búsqueda de `node_modules`, selección y limpieza de cachés.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::{AppContext as _, Context};
use midiskscope_cleaner::{CleanItem, CleanPlan, CleanReport};
use midiskscope_core::CancelToken;
use midiskscope_node::{
    measure, Programs, Project, SearchEvent, SystemToolchain, ToolKind, Toolchain, Tools,
};

use super::{AppState, StateEvent};
use crate::settings::Settings;

/// Búsqueda de `node_modules` en curso.
pub struct NodeSearch {
    /// Carpeta por la que va.
    pub current: Option<PathBuf>,
    cancel: CancelToken,
    id: u64,
}

impl NodeSearch {
    pub fn cancel(&self) {
        self.cancel.cancel();
    }
}

/// Resultado de limpiar una caché.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CacheCleaned {
    pub kind: ToolKind,
    /// Lo liberado o el error.
    pub result: Result<u64, String>,
}

pub struct NodeState {
    toolchain: Arc<dyn Toolchain>,
    /// `None` hasta que se comprueba; `false` si no hay node, npm ni pnpm.
    pub installed: Option<bool>,
    /// `None` hasta la primera lectura.
    pub tools: Option<Arc<Tools>>,
    pub inspecting: Option<CancelToken>,
    /// Dónde se buscan los proyectos.
    pub root: PathBuf,
    /// En el orden en que se encontraron.
    pub projects: Vec<Project>,
    pub search: Option<NodeSearch>,
    /// `true` cuando ya terminó alguna búsqueda (aunque se cancelara).
    pub searched: bool,
    pub cleaning: Option<ToolKind>,
    /// Por la carpeta que se borra (`Project::build_dir`): un proyecto con `node_modules` y
    /// `target` aparece dos veces y cada fila se marca por separado.
    selected: HashSet<PathBuf>,
    next_search: u64,
}

/// Para los tests: ni herramientas ni proyectos.
struct Missing;

impl Toolchain for Missing {
    fn is_installed(&self) -> bool {
        false
    }

    fn inspect(&self, _: &CancelToken) -> Tools {
        Tools::default()
    }

    fn search(&self, _: &Path, _: &CancelToken, _: &mut dyn FnMut(SearchEvent)) -> bool {
        true
    }

    fn clean_cache(&self, kind: ToolKind) -> Result<(), String> {
        Err(format!("{} no está instalado", kind.name()))
    }
}

/// Las herramientas del equipo. `None` en los tests, que no deben recorrer el disco ni ejecutar
/// npm o pnpm del equipo.
fn system_toolchain(programs: Programs) -> Option<Arc<dyn Toolchain>> {
    (!cfg!(test)).then(|| Arc::new(SystemToolchain::new(programs)) as Arc<dyn Toolchain>)
}

impl NodeState {
    /// npm y pnpm donde digan `programs`.
    pub fn new(root: PathBuf, programs: Programs) -> Self {
        let toolchain = system_toolchain(programs).unwrap_or_else(|| Arc::new(Missing));
        Self::with_toolchain(toolchain, root)
    }

    pub fn with_toolchain(toolchain: Arc<dyn Toolchain>, root: PathBuf) -> Self {
        Self {
            toolchain,
            installed: None,
            tools: None,
            inspecting: None,
            root,
            projects: Vec::new(),
            search: None,
            searched: false,
            cleaning: None,
            selected: HashSet::new(),
            next_search: 0,
        }
    }

    /// Si la vista Proyectos no sirve de nada: no hay node, npm ni pnpm y una búsqueda ya
    /// terminó sin encontrar proyectos (MEJORAS C3). Antes de buscar no se sabe.
    pub fn is_unavailable(&self) -> bool {
        self.installed == Some(false) && self.searched && self.projects.is_empty()
    }

    /// `build_dir` es la de [`Project::build_dir`].
    pub fn is_selected(&self, build_dir: &Path) -> bool {
        self.selected.contains(build_dir)
    }

    /// Proyectos marcados, en el orden de la lista.
    pub fn selected(&self) -> Vec<&Project> {
        (self.projects.iter())
            .filter(|project| self.selected.contains(&project.build_dir()))
            .collect()
    }

    /// Lo que se libera al borrar lo marcado.
    pub fn selected_size(&self) -> u64 {
        self.selected().iter().map(|project| project.freeable).sum()
    }

    /// Lo recuperable: la caché de npm y lo que liberan los `node_modules` encontrados.
    /// `None` si aún no se ha leído nada.
    pub fn reclaimable(&self) -> Option<u64> {
        if self.tools.is_none() && !self.searched && self.projects.is_empty() {
            return None;
        }
        let npm_cache = (self.tools.as_ref())
            .and_then(|tools| tools.npm.as_ref()?.cache.as_ref())
            .map_or(0, |cache| cache.size);
        let projects: u64 = self.projects.iter().map(|p| p.freeable).sum();
        Some(npm_cache + projects)
    }

    pub fn is_busy(&self) -> bool {
        self.inspecting.is_some() || self.search.is_some()
    }

    /// Olvida los proyectos cuyo `node_modules` se ha borrado.
    fn forget(&mut self, report: &CleanReport) {
        let removed: HashSet<&Path> = report.done.iter().map(|i| i.path.as_path()).collect();
        let gone = |project: &Project| removed.contains(project.build_dir().as_path());
        for project in self.projects.iter().filter(|p| gone(p)) {
            self.selected.remove(&project.build_dir());
        }
        self.projects.retain(|project| !gone(project));
    }
}

impl AppState {
    /// Guarda la ruta de npm o pnpm (`None`: la del `PATH`) y vuelve a leer las herramientas.
    /// Los proyectos encontrados siguen ahí.
    pub fn set_tool_path(&mut self, kind: ToolKind, path: Option<PathBuf>, cx: &mut Context<Self>) {
        if Settings::get(cx).tool_path(kind) == path.as_ref() {
            return;
        }
        Settings::update(cx, |settings| match kind {
            ToolKind::Npm => settings.npm_path = path,
            ToolKind::Pnpm => settings.pnpm_path = path,
        });
        if let Some(toolchain) = system_toolchain(Settings::get(cx).programs()) {
            self.node.toolchain = toolchain;
        }
        if let Some(inspecting) = self.node.inspecting.take() {
            inspecting.cancel();
        }
        let had_tools = self.node.tools.take().is_some();
        self.node.installed = None;
        self.detect_node(cx);
        if had_tools {
            self.inspect_node(cx);
        }
        cx.notify();
    }

    /// Comprueba en segundo plano si hay node, npm o pnpm, para la barra lateral.
    pub fn detect_node(&mut self, cx: &mut Context<Self>) {
        let toolchain = self.node.toolchain.clone();
        let work = cx.background_spawn(async move { toolchain.is_installed() });
        cx.spawn(async move |this, cx| {
            let installed = work.await;
            let _ = this.update(cx, |this, cx| {
                this.node.installed = Some(installed);
                cx.notify();
            });
        })
        .detach();
    }

    /// Lee las herramientas y busca proyectos. No borra nada.
    pub fn load_node(&mut self, cx: &mut Context<Self>) {
        self.inspect_node(cx);
        let root = self.node.root.clone();
        self.search_node(root, cx);
    }

    /// Versiones, cachés y globales de npm y pnpm.
    pub fn inspect_node(&mut self, cx: &mut Context<Self>) {
        if self.node.inspecting.is_some() || self.node.cleaning.is_some() {
            return;
        }
        let cancel = CancelToken::new();
        self.node.inspecting = Some(cancel.clone());
        cx.notify();
        let toolchain = self.node.toolchain.clone();
        let work = cx.background_spawn(async move {
            let tools = toolchain.inspect(&cancel);
            (!cancel.is_cancelled()).then_some(tools)
        });
        cx.spawn(async move |this, cx| {
            let tools = work.await;
            let _ = this.update(cx, |this, cx| {
                let node = &mut this.node;
                node.inspecting = None;
                if let Some(tools) = tools {
                    let any = tools.node.is_some() || tools.npm.is_some() || tools.pnpm.is_some();
                    node.installed = Some(any);
                    node.tools = Some(Arc::new(tools));
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Busca proyectos bajo `root`, en lugar de la búsqueda anterior.
    pub fn search_node(&mut self, root: PathBuf, cx: &mut Context<Self>) {
        if let Some(search) = self.node.search.take() {
            search.cancel();
        }
        self.node.next_search += 1;
        let id = self.node.next_search;
        let cancel = CancelToken::new();
        self.node.root = root.clone();
        self.node.projects.clear();
        self.node.selected.clear();
        self.node.search = Some(NodeSearch {
            current: None,
            cancel: cancel.clone(),
            id,
        });
        cx.notify();

        let toolchain = self.node.toolchain.clone();
        let (events, received) = flume::unbounded();
        let work = cx.background_spawn(async move {
            toolchain.search(&root, &cancel, &mut |event| {
                let _ = events.send(event);
            })
        });
        cx.spawn(async move |this, cx| {
            while let Ok(event) = received.recv_async().await {
                let applied = this.update(cx, |this, cx| {
                    let Some(search) = this.node.search.as_mut().filter(|s| s.id == id) else {
                        return;
                    };
                    match event {
                        SearchEvent::Visiting(path) => search.current = Some(path),
                        SearchEvent::Found(project) => this.node.projects.push(project),
                    }
                    cx.notify();
                });
                if applied.is_err() {
                    return;
                }
            }
            work.await;
            let _ = this.update(cx, |this, cx| {
                if this.node.search.as_ref().is_some_and(|s| s.id == id) {
                    this.node.search = None;
                    this.node.searched = true;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn set_node_selected(&mut self, project: PathBuf, selected: bool, cx: &mut Context<Self>) {
        self.set_all_node_selected(vec![project], selected, cx);
    }

    /// Marca o desmarca de una vez los proyectos dados.
    pub fn set_all_node_selected(
        &mut self,
        projects: Vec<PathBuf>,
        selected: bool,
        cx: &mut Context<Self>,
    ) {
        let node = &mut self.node;
        for project in projects {
            if !selected {
                node.selected.remove(&project);
            } else if node.projects.iter().any(|p| p.build_dir() == project) {
                node.selected.insert(project);
            }
        }
        cx.notify();
    }

    /// Deja marcados solo los proyectos dados (al cambiar el filtro).
    pub fn retain_node_selected(&mut self, visible: &HashSet<PathBuf>, cx: &mut Context<Self>) {
        let before = self.node.selected.len();
        self.node.selected.retain(|path| visible.contains(path));
        if self.node.selected.len() != before {
            cx.notify();
        }
    }

    /// Plan de borrado de los `node_modules` marcados, con lo que libera cada uno.
    pub fn node_plan(&self) -> CleanPlan {
        let items = (self.node.selected().into_iter())
            .map(|project| CleanItem {
                path: project.build_dir(),
                size: project.freeable,
            })
            .collect();
        midiskscope_cleaner::preview(items, self.protected())
    }

    pub fn can_clean_node_cache(&self) -> bool {
        self.node.cleaning.is_none() && self.node.inspecting.is_none()
    }

    /// Limpia la caché con la herramienta oficial, ya confirmado por el usuario.
    pub fn clean_node_cache(&mut self, kind: ToolKind, cx: &mut Context<Self>) {
        if !self.can_clean_node_cache() {
            return;
        }
        let cache = (self.node.tools.as_ref()).and_then(|tools| tools.get(kind)?.cache.clone());
        self.node.cleaning = Some(kind);
        cx.notify();
        let toolchain = self.node.toolchain.clone();
        let work = cx.background_spawn(async move {
            toolchain.clean_cache(kind).map(|()| {
                cache.map_or(0, |cache| {
                    let after = measure(&cache.path, &CancelToken::new()).size;
                    cache.size.saturating_sub(after)
                })
            })
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                this.node.cleaning = None;
                if let Ok(freed) = result {
                    this.freed += freed;
                    this.refresh_drives(cx);
                }
                cx.emit(StateEvent::NodeCacheCleaned(CacheCleaned { kind, result }));
                this.inspect_node(cx);
            });
        })
        .detach();
    }

    /// Tras borrar desde cualquier vista: quita los proyectos que ya no tienen `node_modules`.
    pub(super) fn forget_node_modules(&mut self, report: &CleanReport) {
        self.node.forget(report);
    }
}

#[cfg(test)]
pub(crate) mod fake;

#[cfg(test)]
mod tests;
