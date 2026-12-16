//! Estado de Node: búsqueda con eventos, selección y lectura de herramientas. Todo con
//! herramientas falsas: nunca se recorre el disco del equipo ni se ejecuta npm o pnpm.

mod cargo;
mod clean;
mod tool_path;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::{AppContext as _, Entity, TestAppContext};
use midiskscope_core::CancelToken;
use midiskscope_node::{SearchEvent, ToolKind, Toolchain, Tools};

use super::fake::{projects, tools, FakeToolchain};
use super::NodeState;
use crate::state::AppState;

/// Una búsqueda guionizada. Las tareas en segundo plano corren dentro del ejecutor de pruebas,
/// así que no puede quedarse esperando: la cancelación la hace la propia herramienta.
pub(super) struct Scripted {
    /// Cuántos proyectos `p0`, `p1`… encuentra.
    pub(super) projects: usize,
    /// Cancela tras encontrar tantos.
    pub(super) cancel_after: Option<usize>,
    /// Sigue emitiendo aunque la cancelen (como una búsqueda lenta que no lo comprueba).
    pub(super) ignore_cancel: bool,
    pub(super) cancel_inspection: bool,
}

impl Scripted {
    pub(super) fn new(projects: usize) -> Self {
        Self {
            projects,
            cancel_after: None,
            ignore_cancel: false,
            cancel_inspection: false,
        }
    }
}

impl Toolchain for Scripted {
    fn is_installed(&self) -> bool {
        true
    }

    fn inspect(&self, cancel: &CancelToken) -> Tools {
        if self.cancel_inspection {
            cancel.cancel();
        }
        tools()
    }

    fn search(
        &self,
        root: &Path,
        cancel: &CancelToken,
        on_event: &mut dyn FnMut(SearchEvent),
    ) -> bool {
        on_event(SearchEvent::Visiting(root.to_path_buf()));
        for i in 0..self.projects {
            if cancel.is_cancelled() && !self.ignore_cancel {
                return false;
            }
            let mut project = projects().remove(0);
            project.name = format!("p{i}");
            project.path = root.join(&project.name);
            on_event(SearchEvent::Found(project));
            if self.cancel_after == Some(i + 1) {
                cancel.cancel();
                return false;
            }
        }
        true
    }

    fn clean_cache(&self, _: ToolKind) -> Result<(), String> {
        Ok(())
    }
}

/// Cuántos proyectos había cada vez que el estado avisó de un cambio.
pub(super) fn counts_seen(
    cx: &mut TestAppContext,
    state: &Entity<AppState>,
) -> Rc<RefCell<Vec<usize>>> {
    let log = Rc::new(RefCell::new(Vec::new()));
    let sink = log.clone();
    cx.update(|cx| {
        cx.observe(state, move |state, cx| {
            sink.borrow_mut().push(state.read(cx).node.projects.len());
        })
        .detach();
    });
    log
}

pub(super) fn new_state(
    cx: &mut TestAppContext,
    toolchain: Arc<dyn Toolchain>,
    root: &str,
) -> Entity<AppState> {
    cx.executor().allow_parking();
    let state = cx.new(AppState::new);
    state.update(cx, |s, _| {
        s.node = NodeState::with_toolchain(toolchain, PathBuf::from(root))
    });
    state
}

pub(super) fn fake_state(cx: &mut TestAppContext, tools: Tools) -> Entity<AppState> {
    let toolchain = Arc::new(FakeToolchain::new(tools, projects()));
    new_state(cx, toolchain, "/fake")
}

pub(super) fn wait_until(
    cx: &mut TestAppContext,
    state: &Entity<AppState>,
    done: impl Fn(&AppState) -> bool,
) {
    for _ in 0..10_000 {
        cx.run_until_parked();
        if state.read_with(cx, |s, _| done(s)) {
            return;
        }
        std::thread::yield_now();
    }
    panic!("la tarea no terminó");
}

pub(super) fn load(cx: &mut TestAppContext, state: &Entity<AppState>) {
    state.update(cx, |s, cx| s.load_node(cx));
    wait_until(cx, state, |s| !s.node.is_busy());
}

fn paths(cx: &mut TestAppContext, state: &Entity<AppState>) -> Vec<PathBuf> {
    state.read_with(cx, |s, _| {
        s.node.projects.iter().map(|p| p.path.clone()).collect()
    })
}

/// Las carpetas que se borran, que es por lo que se marcan las filas.
fn build_dirs(cx: &mut TestAppContext, state: &Entity<AppState>) -> Vec<PathBuf> {
    state.read_with(cx, |s, _| {
        s.node.projects.iter().map(|p| p.build_dir()).collect()
    })
}

#[gpui_kit::test]
fn a_new_state_has_read_nothing(cx: &mut TestAppContext) {
    let state = fake_state(cx, tools());
    state.read_with(cx, |s, _| {
        assert!(s.node.tools.is_none());
        assert!(s.node.projects.is_empty());
        assert!(!s.node.searched);
        assert!(!s.node.is_busy());
        assert_eq!(s.node.reclaimable(), None);
    });
}

#[gpui_kit::test]
fn loading_finds_every_project_under_the_root(cx: &mut TestAppContext) {
    let state = fake_state(cx, tools());
    load(cx, &state);
    let expected: Vec<_> = ["mi-api", "landing", "nuevo"]
        .iter()
        .map(|name| Path::new("/fake").join(name))
        .collect();
    assert_eq!(paths(cx, &state), expected);
    state.read_with(cx, |s, _| {
        assert!(s.node.searched);
        assert!(s.node.search.is_none());
        assert!(s.node.tools.is_some());
    });
}

#[gpui_kit::test]
fn detecting_node_reports_whether_any_tool_is_installed(cx: &mut TestAppContext) {
    let installed = fake_state(cx, tools());
    installed.update(cx, |s, cx| s.detect_node(cx));
    wait_until(cx, &installed, |s| s.node.installed.is_some());
    installed.read_with(cx, |s, _| assert_eq!(s.node.installed, Some(true)));

    let missing = fake_state(cx, Tools::default());
    missing.update(cx, |s, cx| s.detect_node(cx));
    wait_until(cx, &missing, |s| s.node.installed.is_some());
    missing.read_with(cx, |s, _| assert_eq!(s.node.installed, Some(false)));
}

#[gpui_kit::test]
fn loading_without_tools_marks_node_as_not_installed_but_still_searches(cx: &mut TestAppContext) {
    let state = fake_state(cx, Tools::default());
    load(cx, &state);
    state.read_with(cx, |s, _| {
        assert_eq!(s.node.installed, Some(false));
        assert_eq!(s.node.tools.as_deref(), Some(&Tools::default()));
        assert_eq!(s.node.projects.len(), 3);
    });
}

#[gpui_kit::test]
fn results_arrive_one_by_one_while_the_search_runs(cx: &mut TestAppContext) {
    let state = new_state(cx, Arc::new(Scripted::new(3)), "/home");
    let seen = counts_seen(cx, &state);
    state.update(cx, |s, cx| s.search_node("/home".into(), cx));
    wait_until(cx, &state, |s| s.node.search.is_none());
    let seen = seen.borrow();
    for partial in [0, 1, 2, 3] {
        assert!(seen.contains(&partial), "{seen:?}");
    }
    assert!(seen.windows(2).all(|w| w[0] <= w[1]), "{seen:?}");
    state.read_with(cx, |s, _| {
        assert!(s.node.searched);
        assert_eq!(s.node.projects.len(), 3);
    });
}

#[gpui_kit::test]
fn a_search_in_progress_blocks_the_state_and_shows_the_folder(cx: &mut TestAppContext) {
    let state = new_state(cx, Arc::new(Scripted::new(1)), "/home");
    state.update(cx, |s, cx| s.search_node("/home".into(), cx));
    state.read_with(cx, |s, _| {
        assert!(s.node.is_busy());
        assert!(!s.node.searched);
        assert!(s.node.projects.is_empty());
        assert_eq!(s.node.search.as_ref().unwrap().current, None);
    });
    wait_until(cx, &state, |s| s.node.search.is_none());
    state.read_with(cx, |s, _| assert!(!s.node.is_busy()));
}

#[gpui_kit::test]
fn the_folder_being_visited_is_reported_before_the_results(cx: &mut TestAppContext) {
    let state = new_state(cx, Arc::new(Scripted::new(1)), "/home");
    let currents = Rc::new(RefCell::new(Vec::new()));
    let sink = currents.clone();
    cx.update(|cx| {
        cx.observe(&state, move |state, cx| {
            let search = state
                .read(cx)
                .node
                .search
                .as_ref()
                .map(|s| s.current.clone());
            sink.borrow_mut().push(search.flatten());
        })
        .detach();
    });
    state.update(cx, |s, cx| s.search_node("/home".into(), cx));
    wait_until(cx, &state, |s| s.node.search.is_none());
    assert!(currents.borrow().contains(&Some(PathBuf::from("/home"))));
}

#[gpui_kit::test]
fn cancelling_keeps_what_was_found_and_ends_the_search(cx: &mut TestAppContext) {
    let toolchain = Scripted {
        cancel_after: Some(2),
        ..Scripted::new(5)
    };
    let state = new_state(cx, Arc::new(toolchain), "/home");
    state.update(cx, |s, cx| s.search_node("/home".into(), cx));
    wait_until(cx, &state, |s| s.node.search.is_none());
    state.read_with(cx, |s, _| {
        assert!(s.node.searched, "una búsqueda cancelada también termina");
        assert_eq!(s.node.projects.len(), 2);
    });
}

#[gpui_kit::test]
fn cancelling_from_the_state_before_it_runs_finds_nothing(cx: &mut TestAppContext) {
    let state = new_state(cx, Arc::new(Scripted::new(3)), "/home");
    state.update(cx, |s, cx| {
        s.search_node("/home".into(), cx);
        s.node.search.as_ref().unwrap().cancel();
    });
    wait_until(cx, &state, |s| s.node.search.is_none());
    state.read_with(cx, |s, _| {
        assert!(s.node.searched);
        assert!(s.node.projects.is_empty());
    });
}

#[gpui_kit::test]
fn a_new_search_replaces_the_previous_one_and_ignores_its_late_results(cx: &mut TestAppContext) {
    // La búsqueda vieja no mira la cancelación: sus resultados llegan tarde y se descartan.
    let toolchain = Scripted {
        ignore_cancel: true,
        ..Scripted::new(2)
    };
    let state = new_state(cx, Arc::new(toolchain), "/a");
    state.update(cx, |s, cx| s.search_node("/a".into(), cx));
    state.update(cx, |s, cx| s.search_node("/b".into(), cx));
    state.read_with(cx, |s, _| {
        assert!(s.node.projects.is_empty());
        assert_eq!(s.node.root, Path::new("/b"));
    });
    wait_until(cx, &state, |s| s.node.search.is_none());
    assert_eq!(paths(cx, &state), [Path::new("/b/p0"), Path::new("/b/p1")]);
    state.read_with(cx, |s, _| assert!(s.node.searched));
}

#[gpui_kit::test]
fn a_new_search_clears_the_selection(cx: &mut TestAppContext) {
    let state = fake_state(cx, tools());
    load(cx, &state);
    state.update(cx, |s, cx| {
        s.set_node_selected("/fake/mi-api/node_modules".into(), true, cx)
    });
    state.update(cx, |s, cx| s.search_node("/other".into(), cx));
    wait_until(cx, &state, |s| s.node.search.is_none());
    state.read_with(cx, |s, _| {
        assert!(s.node.selected().is_empty());
        assert!(!s.node.is_selected(Path::new("/fake/mi-api")));
    });
}

#[gpui_kit::test]
fn a_cancelled_inspection_keeps_the_previous_tools(cx: &mut TestAppContext) {
    let toolchain = Scripted {
        cancel_inspection: true,
        ..Scripted::new(0)
    };
    let state = new_state(cx, Arc::new(toolchain), "/home");
    state.update(cx, |s, cx| s.inspect_node(cx));
    state.read_with(cx, |s, _| assert!(s.node.is_busy()));
    wait_until(cx, &state, |s| s.node.inspecting.is_none());
    state.read_with(cx, |s, _| assert!(s.node.tools.is_none()));
}

#[gpui_kit::test]
fn selection_ignores_unknown_projects_and_follows_the_list_order(cx: &mut TestAppContext) {
    let state = fake_state(cx, tools());
    load(cx, &state);
    state.update(cx, |s, cx| {
        s.set_node_selected("/fake/missing/node_modules".into(), true, cx);
        s.set_node_selected("/fake/nuevo/node_modules".into(), true, cx);
        s.set_node_selected("/fake/mi-api/node_modules".into(), true, cx);
    });
    state.read_with(cx, |s, _| {
        let names: Vec<_> = s.node.selected().iter().map(|p| p.name.clone()).collect();
        assert_eq!(names, ["mi-api", "nuevo"]);
        assert!(!s.node.is_selected(Path::new("/fake/missing/node_modules")));
        assert_eq!(s.node.selected_size(), 620 + 50);
    });
    state.update(cx, |s, cx| {
        s.set_node_selected("/fake/nuevo/node_modules".into(), false, cx)
    });
    state.read_with(cx, |s, _| assert_eq!(s.node.selected_size(), 620));
}

#[gpui_kit::test]
fn selected_size_counts_only_what_is_freeable(cx: &mut TestAppContext) {
    let state = fake_state(cx, tools());
    load(cx, &state);
    state.update(cx, |s, cx| {
        s.set_node_selected("/fake/landing/node_modules".into(), true, cx)
    });
    // landing pesa 410 pero solo libera 38.
    state.read_with(cx, |s, _| assert_eq!(s.node.selected_size(), 38));
}

#[gpui_kit::test]
fn selecting_and_unselecting_several_at_once(cx: &mut TestAppContext) {
    let state = fake_state(cx, tools());
    load(cx, &state);
    let all = build_dirs(cx, &state);
    state.update(cx, |s, cx| s.set_all_node_selected(all.clone(), true, cx));
    state.read_with(cx, |s, _| assert_eq!(s.node.selected().len(), 3));
    state.update(cx, |s, cx| s.set_all_node_selected(all, false, cx));
    state.read_with(cx, |s, _| assert!(s.node.selected().is_empty()));
}

#[gpui_kit::test]
fn retaining_keeps_only_the_visible_selection(cx: &mut TestAppContext) {
    let state = fake_state(cx, tools());
    load(cx, &state);
    let all = build_dirs(cx, &state);
    state.update(cx, |s, cx| s.set_all_node_selected(all, true, cx));
    let visible = [PathBuf::from("/fake/landing/node_modules")]
        .into_iter()
        .collect();
    state.update(cx, |s, cx| s.retain_node_selected(&visible, cx));
    state.read_with(cx, |s, _| {
        let names: Vec<_> = s.node.selected().iter().map(|p| p.name.clone()).collect();
        assert_eq!(names, ["landing"]);
    });
    state.update(cx, |s, cx| s.retain_node_selected(&Default::default(), cx));
    state.read_with(cx, |s, _| assert!(s.node.selected().is_empty()));
}

#[gpui_kit::test]
fn reclaimable_adds_the_npm_cache_and_the_freeable_of_every_project(cx: &mut TestAppContext) {
    let state = fake_state(cx, tools());
    load(cx, &state);
    // Caché de npm 1400 + 620 + 38 + 50. El store de pnpm no se cuenta.
    state.read_with(cx, |s, _| {
        assert_eq!(s.node.reclaimable(), Some(1400 + 708))
    });
}

#[gpui_kit::test]
fn reclaimable_without_npm_is_only_the_projects(cx: &mut TestAppContext) {
    let mut only_pnpm = tools();
    only_pnpm.npm = None;
    let state = fake_state(cx, only_pnpm);
    load(cx, &state);
    state.read_with(cx, |s, _| assert_eq!(s.node.reclaimable(), Some(708)));
}

#[gpui_kit::test]
fn reclaimable_is_zero_for_an_empty_but_finished_search(cx: &mut TestAppContext) {
    let toolchain = Arc::new(FakeToolchain::new(Tools::default(), Vec::new()));
    let state = new_state(cx, toolchain, "/fake");
    load(cx, &state);
    state.read_with(cx, |s, _| assert_eq!(s.node.reclaimable(), Some(0)));
}

#[gpui_kit::test]
fn node_is_unavailable_only_after_an_empty_search_without_tools(cx: &mut TestAppContext) {
    let toolchain = Arc::new(FakeToolchain::new(Tools::default(), Vec::new()));
    let state = new_state(cx, toolchain, "/fake");
    state.read_with(cx, |s, _| {
        assert!(!s.node.is_unavailable(), "antes de buscar")
    });
    load(cx, &state);
    state.read_with(cx, |s, _| assert!(s.node.is_unavailable()));
}

#[gpui_kit::test]
fn node_is_available_when_projects_exist_even_without_tools(cx: &mut TestAppContext) {
    let state = fake_state(cx, Tools::default());
    load(cx, &state);
    state.read_with(cx, |s, _| {
        assert_eq!(s.node.installed, Some(false));
        assert!(!s.node.is_unavailable());
    });
}

#[gpui_kit::test]
fn node_is_available_with_tools_and_no_projects(cx: &mut TestAppContext) {
    let toolchain = Arc::new(FakeToolchain::new(tools(), Vec::new()));
    let state = new_state(cx, toolchain, "/fake");
    load(cx, &state);
    state.read_with(cx, |s, _| {
        assert!(s.node.projects.is_empty());
        assert!(!s.node.is_unavailable());
    });
}
