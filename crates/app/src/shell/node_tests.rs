//! Shell con Node: insignia de la barra lateral, carga al entrar con Ctrl+6, Ctrl+R y avisos de
//! la limpieza de cachés. Las herramientas son siempre las falsas.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::Root;
use gpui_kit::{px, Entity, TestAppContext, VisualTestContext};
use midiskscope_node::{ToolKind, Tools};

use super::*;
use crate::state::{fake_projects, fake_tools, CacheCleaned, FakeToolchain, NodeState};

fn open_with(
    cx: &mut TestAppContext,
    tools: Tools,
) -> (Entity<Shell>, Arc<FakeToolchain>, &mut VisualTestContext) {
    open_with_projects(cx, tools, fake_projects())
}

fn open_with_projects(
    cx: &mut TestAppContext,
    tools: Tools,
    projects: Vec<midiskscope_node::Project>,
) -> (Entity<Shell>, Arc<FakeToolchain>, &mut VisualTestContext) {
    cx.update(crate::init);
    cx.executor().allow_parking();
    let toolchain = Arc::new(FakeToolchain::new(tools, projects));
    let slot = Rc::new(RefCell::new(None));
    let sink = slot.clone();
    let chain = toolchain.clone();
    let (_, vcx) = cx.add_window_view(move |window, cx| {
        let shell = cx.new(|cx| Shell::new(window, cx));
        shell.read(cx).state.clone().update(cx, |state, cx| {
            state.node = NodeState::with_toolchain(chain, PathBuf::from("/fake"));
            state.detect_node(cx);
        });
        *sink.borrow_mut() = Some(shell.clone());
        Root::new(shell, window, cx)
    });
    vcx.simulate_resize(gpui_kit::size(px(1280.), px(800.)));
    let shell = slot.borrow_mut().take().unwrap();
    let state = state_of(&shell, vcx);
    wait(vcx, &state, |s| s.node.installed.is_some());
    (shell, toolchain, vcx)
}

fn wait(cx: &mut VisualTestContext, state: &Entity<AppState>, done: impl Fn(&AppState) -> bool) {
    for _ in 0..10_000 {
        cx.run_until_parked();
        if state.read_with(cx, |s, _| done(s)) {
            return;
        }
        std::thread::yield_now();
    }
    panic!("la tarea no terminó");
}

fn state_of(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Entity<AppState> {
    shell.read_with(cx, |s, _| s.state.clone())
}

fn badge(shell: &Entity<Shell>, view: View, cx: &mut VisualTestContext) -> Option<String> {
    shell.update(cx, |shell, cx| {
        let item = shell.nav_item(view, cx);
        item.badge_text().map(|text| text.to_string())
    })
}

fn notifications(cx: &mut VisualTestContext) -> usize {
    cx.update(|window, cx| window.notifications(cx).len())
}

fn cleaned(kind: ToolKind, result: Result<u64, String>) -> StateEvent {
    StateEvent::NodeCacheCleaned(CacheCleaned { kind, result })
}

/// Busca proyectos y espera a que termine.
fn search(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    let state = state_of(shell, cx);
    state.update(cx, |s, cx| s.load_node(cx));
    wait(cx, &state, |s| s.node.searched && !s.node.is_busy());
}

#[gpui_kit::test]
fn the_badge_shows_only_without_tools_nor_projects(cx: &mut TestAppContext) {
    let (shell, _, cx) = open_with_projects(cx, Tools::default(), Vec::new());
    assert_eq!(
        badge(&shell, View::Node, cx),
        None,
        "antes de buscar no se sabe"
    );
    search(&shell, cx);
    let expected = cx.update(|_, cx| t("nav-unavailable", cx).to_string());
    assert_eq!(badge(&shell, View::Node, cx), Some(expected));
    assert_eq!(badge(&shell, View::Clean, cx), None);
    assert_eq!(badge(&shell, View::Summary, cx), None);
}

#[gpui_kit::test]
fn projects_without_tools_show_no_badge(cx: &mut TestAppContext) {
    let (shell, _, cx) = open_with(cx, Tools::default());
    search(&shell, cx);
    let state = state_of(&shell, cx);
    state.read_with(cx, |s, _| {
        assert_eq!(s.node.installed, Some(false));
        assert!(!s.node.projects.is_empty());
    });
    assert_eq!(badge(&shell, View::Node, cx), None);
}

#[gpui_kit::test]
fn there_is_no_badge_when_a_tool_is_installed(cx: &mut TestAppContext) {
    let (shell, _, cx) = open_with_projects(cx, fake_tools(), Vec::new());
    search(&shell, cx);
    assert_eq!(
        state_of(&shell, cx).read_with(cx, |s, _| s.node.installed),
        Some(true)
    );
    assert_eq!(badge(&shell, View::Node, cx), None);
}

#[gpui_kit::test]
fn the_badge_follows_the_tools_when_they_appear(cx: &mut TestAppContext) {
    let (shell, toolchain, cx) = open_with_projects(cx, Tools::default(), Vec::new());
    search(&shell, cx);
    assert!(badge(&shell, View::Node, cx).is_some());
    *toolchain.tools.lock().unwrap() = fake_tools();
    let state = state_of(&shell, cx);
    state.update(cx, |s, cx| s.inspect_node(cx));
    wait(cx, &state, |s| s.node.tools.is_some() && !s.node.is_busy());
    assert_eq!(badge(&shell, View::Node, cx), None);
    assert!(!shell.read_with(cx, |s, _| s.node_unavailable));
}

#[gpui_kit::test]
fn entering_node_loads_it_once(cx: &mut TestAppContext) {
    let (shell, toolchain, cx) = open_with(cx, fake_tools());
    let state = state_of(&shell, cx);
    state.read_with(cx, |s, _| {
        assert!(s.node.tools.is_none(), "al abrir no se lee");
        assert!(!s.node.searched);
    });
    assert!(toolchain.searched.lock().unwrap().is_empty());

    cx.simulate_keystrokes("ctrl-6");
    assert_eq!(shell.read_with(cx, |s, _| s.active), View::Node);
    wait(cx, &state, |s| s.node.searched && !s.node.is_busy());
    assert_eq!(
        *toolchain.searched.lock().unwrap(),
        [PathBuf::from("/fake")]
    );

    cx.simulate_keystrokes("ctrl-1 ctrl-6");
    cx.run_until_parked();
    assert_eq!(toolchain.searched.lock().unwrap().len(), 1);
}

#[gpui_kit::test]
fn ctrl_r_in_node_searches_again_without_scanning(cx: &mut TestAppContext) {
    let (shell, toolchain, cx) = open_with(cx, fake_tools());
    let state = state_of(&shell, cx);
    cx.simulate_keystrokes("ctrl-6");
    wait(cx, &state, |s| s.node.searched && !s.node.is_busy());
    cx.simulate_keystrokes("ctrl-r");
    wait(cx, &state, |s| !s.node.is_busy());
    assert_eq!(toolchain.searched.lock().unwrap().len(), 2);
    state.read_with(cx, |s, _| assert!(s.scan.is_none()));
}

#[gpui_kit::test]
fn ctrl_r_in_node_is_ignored_while_it_is_busy(cx: &mut TestAppContext) {
    let (shell, toolchain, cx) = open_with(cx, fake_tools());
    let state = state_of(&shell, cx);
    cx.simulate_keystrokes("ctrl-6");
    wait(cx, &state, |s| s.node.searched && !s.node.is_busy());
    state.update(cx, |s, _| {
        s.node.inspecting = Some(midiskscope_core::CancelToken::new())
    });
    cx.simulate_keystrokes("ctrl-r");
    cx.run_until_parked();
    assert_eq!(toolchain.searched.lock().unwrap().len(), 1);
}

#[gpui_kit::test]
fn global_shortcuts_work_from_node_without_tools(cx: &mut TestAppContext) {
    let (shell, _, cx) = open_with(cx, Tools::default());
    let state = state_of(&shell, cx);
    cx.simulate_keystrokes("ctrl-6");
    wait(cx, &state, |s| s.node.searched && !s.node.is_busy());
    cx.simulate_keystrokes("ctrl-b");
    assert!(shell.read_with(cx, |s, _| s.collapsed));
    cx.simulate_keystrokes("ctrl-5 ctrl-1");
    assert_eq!(shell.read_with(cx, |s, _| s.active), View::Summary);
}

#[gpui_kit::test]
fn a_cleaned_cache_raises_one_notification(cx: &mut TestAppContext) {
    let (shell, _, cx) = open_with(cx, fake_tools());
    let state = state_of(&shell, cx);
    assert_eq!(notifications(cx), 0);
    state.update(cx, |_, cx| cx.emit(cleaned(ToolKind::Npm, Ok(1400))));
    cx.run_until_parked();
    assert_eq!(notifications(cx), 1);
}

#[gpui_kit::test]
fn a_failed_cache_cleanup_raises_one_notification(cx: &mut TestAppContext) {
    let (shell, _, cx) = open_with(cx, fake_tools());
    let state = state_of(&shell, cx);
    state.update(cx, |_, cx| {
        cx.emit(cleaned(ToolKind::Pnpm, Err("EACCES".into())))
    });
    cx.run_until_parked();
    assert_eq!(notifications(cx), 1);
}

#[gpui_kit::test]
fn cleaning_a_cache_through_the_state_notifies_the_result(cx: &mut TestAppContext) {
    let (shell, _, cx) = open_with(cx, fake_tools());
    let state = state_of(&shell, cx);
    cx.simulate_keystrokes("ctrl-6");
    wait(cx, &state, |s| s.node.searched && !s.node.is_busy());
    state.update(cx, |s, cx| s.clean_node_cache(ToolKind::Npm, cx));
    wait(cx, &state, |s| {
        s.node.cleaning.is_none() && s.node.inspecting.is_none()
    });
    assert_eq!(notifications(cx), 1);
}
