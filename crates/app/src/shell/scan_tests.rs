//! Shell, Resumen y Explorar con y sin escaneo. Sin `Root`: no se provocan toasts ni diálogos
//! (un fallo de escaneo o un borrado los emitirían), así que solo se escanean carpetas válidas.

use std::fs;
use std::path::Path;

use gpui_kit::{px, Entity, FocusHandle, TestAppContext, VisualTestContext};
use tempfile::TempDir;

use super::*;
use crate::state::ScanStatus;
use midiskscope_scanner::NodeId;

fn open(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
    cx.update(crate::init);
    cx.executor().allow_parking();
    let (shell, cx) = cx.add_window_view(Shell::new);
    cx.simulate_resize(gpui_kit::size(px(1280.), px(800.)));
    (shell, cx)
}

fn sample() -> TempDir {
    let dir = TempDir::new().unwrap();
    fs::create_dir_all(dir.path().join("docs")).unwrap();
    fs::write(dir.path().join("docs/a.txt"), vec![b'x'; 300]).unwrap();
    fs::write(dir.path().join("video.mp4"), vec![b'x'; 5000]).unwrap();
    dir
}

fn state_of(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Entity<AppState> {
    shell.read_with(cx, |shell, _| shell.state.clone())
}

fn start(state: &Entity<AppState>, root: &Path, cx: &mut VisualTestContext) {
    let root = root.to_owned();
    state.update(cx, |state, cx| state.start_scan(root, cx));
}

fn wait_scan(state: &Entity<AppState>, cx: &mut VisualTestContext) {
    for _ in 0..10_000 {
        cx.run_until_parked();
        if state.read_with(cx, |s, _| !s.is_scanning()) {
            return;
        }
        std::thread::yield_now();
    }
    panic!("el escaneo no terminó");
}

fn status(state: &Entity<AppState>, cx: &mut VisualTestContext) -> ScanStatus {
    state.read_with(cx, |s, _| s.scan.as_ref().unwrap().status.clone())
}

fn root_size(state: &Entity<AppState>, cx: &mut VisualTestContext) -> u64 {
    state.read_with(cx, |s, _| {
        s.scan.as_ref().unwrap().tree.read().node(NodeId::ROOT).size
    })
}

fn focused(cx: &mut VisualTestContext) -> Option<FocusHandle> {
    cx.update(|window, cx| window.focused(cx))
}

#[gpui_kit::test]
fn summary_and_explore_render_without_a_scan(cx: &mut TestAppContext) {
    let (shell, cx) = open(cx);
    for keys in ["ctrl-2", "ctrl-1", "ctrl-2"] {
        cx.simulate_keystrokes(keys);
        cx.simulate_resize(gpui_kit::size(px(1000.), px(700.)));
    }
    assert_eq!(shell.read_with(cx, |s, _| s.active), View::Explore);
    let state = state_of(&shell, cx);
    state.read_with(cx, |state, _| assert!(state.scan.is_none()));
}

#[gpui_kit::test]
fn summary_and_explore_render_with_a_finished_scan(cx: &mut TestAppContext) {
    let (shell, cx) = open(cx);
    let (state, dir) = (state_of(&shell, cx), sample());
    start(&state, dir.path(), cx);
    wait_scan(&state, cx);
    assert_eq!(status(&state, cx), ScanStatus::Completed);
    assert_eq!(root_size(&state, cx), 5300);

    for keys in ["ctrl-1", "ctrl-2", "ctrl-1"] {
        cx.simulate_keystrokes(keys);
        cx.simulate_resize(gpui_kit::size(px(1100.), px(700.)));
    }
    // Una ventana mínima y otra grande también se dibujan.
    for (w, h) in [(960., 600.), (1920., 1080.)] {
        cx.simulate_resize(gpui_kit::size(px(w), px(h)));
    }
    assert_eq!(shell.read_with(cx, |s, _| s.active), View::Summary);
}

#[gpui_kit::test]
fn explore_renders_while_a_scan_is_running(cx: &mut TestAppContext) {
    let (shell, cx) = open(cx);
    let (state, dir) = (state_of(&shell, cx), sample());
    cx.simulate_keystrokes("ctrl-2");
    start(&state, dir.path(), cx);
    assert!(state.read_with(cx, |s, _| s.is_scanning()));
    cx.simulate_resize(gpui_kit::size(px(1200.), px(750.)));
    wait_scan(&state, cx);
    cx.simulate_resize(gpui_kit::size(px(1100.), px(750.)));
}

#[gpui_kit::test]
fn ctrl_f_opens_explore_from_summary(cx: &mut TestAppContext) {
    let (shell, cx) = open(cx);
    assert_eq!(shell.read_with(cx, |s, _| s.active), View::Summary);
    cx.simulate_keystrokes("ctrl-f");
    assert_eq!(shell.read_with(cx, |s, _| s.active), View::Explore);
}

#[gpui_kit::test]
fn ctrl_f_focuses_the_search_box_only_when_there_is_a_scan(cx: &mut TestAppContext) {
    let (shell, cx) = open(cx);
    cx.simulate_keystrokes("ctrl-f");
    let without_scan = focused(cx);
    assert!(without_scan.is_some());

    let (state, dir) = (state_of(&shell, cx), sample());
    start(&state, dir.path(), cx);
    wait_scan(&state, cx);
    cx.simulate_keystrokes("ctrl-1 ctrl-f");
    assert_eq!(shell.read_with(cx, |s, _| s.active), View::Explore);
    let with_scan = focused(cx);
    assert!(with_scan.is_some());
    assert_ne!(with_scan, without_scan, "el foco debe ir al buscador");
}

#[gpui_kit::test]
fn ctrl_f_does_nothing_outside_summary_and_explore(cx: &mut TestAppContext) {
    let (shell, cx) = open(cx);
    cx.simulate_keystrokes("ctrl-3");
    cx.simulate_keystrokes("ctrl-f");
    assert_eq!(shell.read_with(cx, |s, _| s.active), View::Clean);
}

#[gpui_kit::test]
fn escape_cancels_a_running_scan(cx: &mut TestAppContext) {
    let (shell, cx) = open(cx);
    let (state, dir) = (state_of(&shell, cx), sample());
    start(&state, dir.path(), cx);
    assert!(state.read_with(cx, |s, _| s.is_scanning()));
    cx.simulate_keystrokes("escape");
    wait_scan(&state, cx);
    assert_eq!(status(&state, cx), ScanStatus::Cancelled);
}

#[gpui_kit::test]
fn escape_without_a_task_changes_nothing(cx: &mut TestAppContext) {
    let (shell, cx) = open(cx);
    cx.simulate_keystrokes("escape");
    let state = state_of(&shell, cx);
    state.read_with(cx, |s, _| assert!(s.scan.is_none()));
    assert_eq!(shell.read_with(cx, |s, _| s.active), View::Summary);

    let dir = sample();
    start(&state, dir.path(), cx);
    wait_scan(&state, cx);
    cx.simulate_keystrokes("escape");
    assert_eq!(status(&state, cx), ScanStatus::Completed);
}

#[gpui_kit::test]
fn ctrl_r_rescans_from_summary_but_not_from_other_views(cx: &mut TestAppContext) {
    let (shell, cx) = open(cx);
    let (state, dir) = (state_of(&shell, cx), sample());
    start(&state, dir.path(), cx);
    wait_scan(&state, cx);
    fs::write(dir.path().join("extra.bin"), vec![b'x'; 100]).unwrap();

    cx.simulate_keystrokes("ctrl-3 ctrl-r");
    wait_scan(&state, cx);
    assert_eq!(root_size(&state, cx), 5300, "en Limpieza no se reescanea");

    cx.simulate_keystrokes("ctrl-1 ctrl-r");
    wait_scan(&state, cx);
    assert_eq!(root_size(&state, cx), 5400);
}

#[gpui_kit::test]
fn state_navigate_event_changes_the_active_view(cx: &mut TestAppContext) {
    let (shell, cx) = open(cx);
    let state = state_of(&shell, cx);
    state.update(cx, |_, cx| cx.emit(StateEvent::Navigate(View::Explore)));
    cx.run_until_parked();
    assert_eq!(shell.read_with(cx, |s, _| s.active), View::Explore);
}
