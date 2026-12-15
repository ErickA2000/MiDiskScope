//! Vista Node con herramientas falsas: carga, filtro, selección, atajos y limpieza de cachés.
//! Nunca se recorre el disco del equipo ni se ejecuta npm o pnpm.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::{Root, WindowExt as _};
use gpui_kit::{px, AppContext as _, Entity, TestAppContext, VisualTestContext};
use midiskscope_node::{ToolKind, Tools};

use super::*;
use crate::state::{fake_projects, fake_tools, FakeToolchain, NodeState};

pub(super) struct Env {
    pub(super) view: Entity<NodeView>,
    pub(super) state: Entity<AppState>,
    pub(super) toolchain: Arc<FakeToolchain>,
}

pub(super) fn open_with(cx: &mut TestAppContext, tools: Tools) -> (Env, &mut VisualTestContext) {
    cx.update(crate::init);
    cx.executor().allow_parking();
    let toolchain = Arc::new(FakeToolchain::new(tools, fake_projects()));
    let state = cx.new(AppState::new);
    let chain = toolchain.clone();
    state.update(cx, |s, _| {
        s.node = NodeState::with_toolchain(chain, PathBuf::from("/fake"))
    });
    let host = state.clone();
    let slot = Rc::new(RefCell::new(None));
    let sink = slot.clone();
    let (_, vcx) = cx.add_window_view(move |window, cx| {
        let view = cx.new(|cx| NodeView::new(host, cx));
        *sink.borrow_mut() = Some(view.clone());
        Root::new(view, window, cx)
    });
    vcx.simulate_resize(gpui_kit::size(px(1200.), px(800.)));
    let view = slot.borrow_mut().take().unwrap();
    (
        Env {
            view,
            state,
            toolchain,
        },
        vcx,
    )
}

pub(super) fn wait(
    cx: &mut VisualTestContext,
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

pub(super) fn open_loaded(cx: &mut TestAppContext) -> (Env, &mut VisualTestContext) {
    let (env, cx) = open_with(cx, fake_tools());
    env.state.update(cx, |s, cx| s.load_node(cx));
    wait(cx, &env.state, |s| !s.node.is_busy());
    (env, cx)
}

fn focus(env: &Env, cx: &mut VisualTestContext) {
    cx.update(|window, cx| env.view.update(cx, |v, cx| v.focus(window, cx)));
}

fn has_dialog(cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| window.has_active_dialog(cx))
}

fn selected_names(env: &Env, cx: &mut VisualTestContext) -> Vec<String> {
    env.state.read_with(cx, |s, _| {
        let mut names: Vec<_> = s.node.selected().iter().map(|p| p.name.clone()).collect();
        names.sort();
        names
    })
}

#[gpui_kit::test]
fn loading_reads_the_tools_and_finds_the_projects(cx: &mut TestAppContext) {
    let (env, cx) = open_loaded(cx);
    let (count, searched) = env
        .state
        .read_with(cx, |s, _| (s.node.projects.len(), s.node.searched));
    assert_eq!(count, 3);
    assert!(searched);
    let subtitle = cx.update(|_, cx| env.view.read(cx).subtitle(cx));
    assert_eq!(
        subtitle.as_deref(),
        Some("npm 10.9.2 · pnpm 9.15.0 · Node 22.12.0")
    );
}

#[gpui_kit::test]
fn ctrl_a_selects_what_the_filter_shows(cx: &mut TestAppContext) {
    let (env, cx) = open_loaded(cx);
    env.view.update(cx, |v, cx| v.set_age(Age::Quarter, cx));
    focus(&env, cx);
    cx.simulate_keystrokes("ctrl-a");
    assert_eq!(selected_names(&env, cx), ["landing", "mi-api"]);
}

#[gpui_kit::test]
fn a_stricter_filter_unselects_what_it_hides(cx: &mut TestAppContext) {
    let (env, cx) = open_loaded(cx);
    focus(&env, cx);
    cx.simulate_keystrokes("ctrl-a");
    assert_eq!(selected_names(&env, cx).len(), 3);
    env.view.update(cx, |v, cx| v.set_age(Age::Year, cx));
    assert_eq!(selected_names(&env, cx), ["landing"]);
}

#[gpui_kit::test]
fn delete_with_a_selection_opens_the_confirmation(cx: &mut TestAppContext) {
    let (env, cx) = open_loaded(cx);
    focus(&env, cx);
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_keystrokes("delete");
    cx.run_until_parked();
    assert!(has_dialog(cx));
}

#[gpui_kit::test]
fn the_plan_frees_only_what_is_not_linked_to_the_store(cx: &mut TestAppContext) {
    let (env, cx) = open_loaded(cx);
    focus(&env, cx);
    cx.simulate_keystrokes("ctrl-a");
    let plan = env.state.read_with(cx, |s, _| s.node_plan());
    // mi-api 620 + landing 38 (de 410) + nuevo 50.
    assert_eq!(plan.total_size(), 620 + 38 + 50);
    assert!(plan
        .items
        .iter()
        .all(|item| item.path.ends_with("node_modules")));
}

#[gpui_kit::test]
fn cleaning_a_cache_runs_the_tool_and_reads_again(cx: &mut TestAppContext) {
    let (env, cx) = open_loaded(cx);
    env.state
        .update(cx, |s, cx| s.clean_node_cache(ToolKind::Npm, cx));
    wait(cx, &env.state, |s| {
        s.node.cleaning.is_none() && s.node.inspecting.is_none()
    });
    assert_eq!(*env.toolchain.cleaned.lock().unwrap(), [ToolKind::Npm]);
    let size = env.state.read_with(cx, |s, _| {
        let tools = s.node.tools.clone().unwrap();
        tools.npm.as_ref().unwrap().cache.as_ref().unwrap().size
    });
    assert_eq!(size, 0);
}
