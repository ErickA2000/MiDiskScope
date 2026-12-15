//! Plan de borrado, borrado real en un directorio temporal y limpieza de cachés.

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::{Entity, TestAppContext};
use midiskscope_cleaner::DeleteMode;
use midiskscope_core::CancelToken;
use midiskscope_node::{ToolKind, Tools};

use super::{fake_state, load, new_state, wait_until};
use crate::state::node::fake::{projects, tools, FakeToolchain};
use crate::state::{AppState, CacheCleaned, StateEvent};

fn cache_events(
    cx: &mut TestAppContext,
    state: &Entity<AppState>,
) -> Rc<RefCell<Vec<CacheCleaned>>> {
    let log = Rc::new(RefCell::new(Vec::new()));
    let sink = log.clone();
    cx.update(|cx| {
        cx.subscribe(state, move |_, event: &StateEvent, _| {
            if let StateEvent::NodeCacheCleaned(cleaned) = event {
                sink.borrow_mut().push(cleaned.clone());
            }
        })
        .detach();
    });
    log
}

fn idle(s: &AppState) -> bool {
    s.node.cleaning.is_none() && s.node.inspecting.is_none()
}

/// Los tres proyectos falsos, con un `node_modules` real bajo `root`.
fn on_disk(cx: &mut TestAppContext, root: &Path) -> Entity<AppState> {
    for name in ["mi-api", "landing", "nuevo"] {
        let modules = root.join(name).join("node_modules");
        fs::create_dir_all(&modules).unwrap();
        fs::write(modules.join("index.js"), b"x").unwrap();
        fs::write(root.join(name).join("package.json"), b"{}").unwrap();
    }
    let toolchain = Arc::new(FakeToolchain::new(tools(), projects()));
    let state = new_state(cx, toolchain, root.to_str().unwrap());
    load(cx, &state);
    state
}

fn select(cx: &mut TestAppContext, state: &Entity<AppState>, root: &Path, names: &[&str]) {
    for name in names {
        let path = root.join(name).join("node_modules");
        state.update(cx, |s, cx| s.set_node_selected(path, true, cx));
    }
}

#[gpui_kit::test]
fn the_plan_of_an_empty_selection_is_empty(cx: &mut TestAppContext) {
    let state = fake_state(cx, tools());
    load(cx, &state);
    let plan = state.read_with(cx, |s, _| s.node_plan());
    assert!(plan.items.is_empty());
    assert_eq!(plan.total_size(), 0);
}

#[gpui_kit::test]
fn the_plan_lists_each_node_modules_with_what_it_frees(cx: &mut TestAppContext) {
    let state = fake_state(cx, tools());
    load(cx, &state);
    select(cx, &state, Path::new("/fake"), &["landing", "mi-api"]);
    let plan = state.read_with(cx, |s, _| s.node_plan());
    let items: Vec<_> = plan
        .items
        .iter()
        .map(|i| (i.path.clone(), i.size))
        .collect();
    assert_eq!(
        items,
        [
            (PathBuf::from("/fake/mi-api/node_modules"), 620),
            (PathBuf::from("/fake/landing/node_modules"), 38),
        ]
    );
    assert_eq!(plan.total_size(), 658);
}

#[gpui_kit::test]
fn deleting_removes_the_projects_and_their_selection(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let state = on_disk(cx, root);
    select(cx, &state, root, &["mi-api", "nuevo"]);
    let plan = state.read_with(cx, |s, _| s.node_plan());
    state.update(cx, |s, cx| s.delete(plan, DeleteMode::Permanent, cx));
    wait_until(cx, &state, |s| s.node.projects.len() == 1);

    assert!(!root.join("mi-api/node_modules").exists());
    assert!(!root.join("nuevo/node_modules").exists());
    assert!(root.join("landing/node_modules").exists());
    // Solo se borra node_modules: el proyecto sigue.
    assert!(root.join("mi-api/package.json").exists());
    state.read_with(cx, |s, _| {
        assert_eq!(s.node.projects[0].name, "landing");
        assert!(s.node.selected().is_empty());
        assert!(!s.node.is_selected(&root.join("mi-api/node_modules")));
        assert_eq!(s.freed, 620 + 50);
        // Lo recuperable ya no cuenta lo borrado: caché 1400 + landing 38.
        assert_eq!(s.node.reclaimable(), Some(1400 + 38));
    });
}

#[gpui_kit::test]
fn a_failed_deletion_keeps_the_project_in_the_list(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let state = on_disk(cx, root);
    select(cx, &state, root, &["landing", "nuevo"]);
    let plan = state.read_with(cx, |s, _| s.node_plan());
    // Desaparece del disco tras preparar el plan: borrarla falla.
    fs::remove_dir_all(root.join("nuevo/node_modules")).unwrap();
    state.update(cx, |s, cx| s.delete(plan, DeleteMode::Permanent, cx));
    wait_until(cx, &state, |s| s.node.projects.len() == 2);

    assert!(!root.join("landing/node_modules").exists());
    state.read_with(cx, |s, _| {
        let names: Vec<_> = s.node.projects.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["mi-api", "nuevo"]);
        assert!(s.node.is_selected(&root.join("nuevo/node_modules")));
        assert!(!s.node.is_selected(&root.join("landing/node_modules")));
    });
}

#[gpui_kit::test]
fn cleaning_a_cache_emits_what_was_freed_and_reads_the_tools_again(cx: &mut TestAppContext) {
    let state = fake_state(cx, tools());
    let log = cache_events(cx, &state);
    load(cx, &state);
    state.update(cx, |s, cx| s.clean_node_cache(ToolKind::Npm, cx));
    state.read_with(cx, |s, _| {
        assert_eq!(s.node.cleaning, Some(ToolKind::Npm));
        assert!(!s.can_clean_node_cache());
    });
    wait_until(cx, &state, idle);
    assert_eq!(
        *log.borrow(),
        [CacheCleaned {
            kind: ToolKind::Npm,
            result: Ok(1400),
        }]
    );
    state.read_with(cx, |s, _| {
        assert_eq!(s.freed, 1400);
        assert!(s.can_clean_node_cache());
        let tools = s.node.tools.clone().unwrap();
        assert_eq!(tools.npm.as_ref().unwrap().cache.as_ref().unwrap().size, 0);
        // El store de pnpm no se toca al limpiar npm.
        assert_eq!(
            tools.pnpm.as_ref().unwrap().cache.as_ref().unwrap().size,
            3800
        );
    });
}

#[gpui_kit::test]
fn a_failing_cleanup_emits_the_error_and_frees_nothing(cx: &mut TestAppContext) {
    // Sin pnpm instalado, la limpieza del store falla.
    let mut only_npm = tools();
    only_npm.pnpm = None;
    let state = fake_state(cx, only_npm);
    let log = cache_events(cx, &state);
    load(cx, &state);
    state.update(cx, |s, cx| s.clean_node_cache(ToolKind::Pnpm, cx));
    wait_until(cx, &state, idle);
    let log = log.borrow();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].kind, ToolKind::Pnpm);
    assert!(log[0].result.is_err(), "{:?}", log[0]);
    state.read_with(cx, |s, _| {
        assert_eq!(s.freed, 0);
        assert!(s.node.cleaning.is_none());
        assert!(s.node.tools.is_some());
    });
}

#[gpui_kit::test]
fn cleaning_while_the_tools_are_being_read_is_ignored(cx: &mut TestAppContext) {
    let state = fake_state(cx, tools());
    let log = cache_events(cx, &state);
    load(cx, &state);
    state.update(cx, |s, _| s.node.inspecting = Some(CancelToken::new()));
    state.read_with(cx, |s, _| assert!(!s.can_clean_node_cache()));
    state.update(cx, |s, cx| s.clean_node_cache(ToolKind::Npm, cx));
    cx.run_until_parked();
    state.read_with(cx, |s, _| assert!(s.node.cleaning.is_none()));
    assert!(log.borrow().is_empty());
}

#[gpui_kit::test]
fn the_tools_are_not_read_again_while_a_cache_is_cleaning(cx: &mut TestAppContext) {
    let state = fake_state(cx, Tools::default());
    state.update(cx, |s, _| s.node.cleaning = Some(ToolKind::Npm));
    state.update(cx, |s, cx| s.inspect_node(cx));
    state.read_with(cx, |s, _| assert!(s.node.inspecting.is_none()));
}
