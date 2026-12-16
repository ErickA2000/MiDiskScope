//! Explorar: el reescaneo de la carpeta seleccionada. Solo escanea carpetas temporales.

use std::fs;
use std::path::Path;

use gpui_kit::{px, Entity, TestAppContext, VisualTestContext};
use midiskscope_scanner::NodeId;
use tempfile::TempDir;

use super::*;
use crate::state::ScanStatus;

fn open(
    cx: &mut TestAppContext,
) -> (
    Entity<AppState>,
    Entity<ExploreView>,
    &mut VisualTestContext,
) {
    cx.update(crate::init);
    cx.executor().allow_parking();
    let state = cx.new(AppState::new);
    let for_view = state.clone();
    let (view, cx) = cx.add_window_view(|window, cx| ExploreView::new(for_view, window, cx));
    cx.simulate_resize(gpui_kit::size(px(1280.), px(800.)));
    (state, view, cx)
}

/// root/{a/f.bin 40, d.txt 100}
fn sample() -> TempDir {
    let dir = TempDir::new().unwrap();
    fs::create_dir_all(dir.path().join("a")).unwrap();
    fs::write(dir.path().join("a/f.bin"), vec![b'x'; 40]).unwrap();
    fs::write(dir.path().join("d.txt"), vec![b'x'; 100]).unwrap();
    dir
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

fn scanned(state: &Entity<AppState>, root: &Path, cx: &mut VisualTestContext) {
    let root = root.to_owned();
    state.update(cx, |s, cx| s.start_scan(root, cx));
    wait_scan(state, cx);
}

fn select(state: &Entity<AppState>, path: &Path, cx: &mut VisualTestContext) -> NodeId {
    state.update(cx, |s, _| {
        let scan = s.scan.as_mut().unwrap();
        let id = scan.tree.read().find(path).unwrap();
        scan.selected = id;
        id
    })
}

#[gpui_kit::test]
fn rescan_selected_rescans_the_selected_folder_only(cx: &mut TestAppContext) {
    let (state, view, cx) = open(cx);
    let dir = sample();
    scanned(&state, dir.path(), cx);
    let a = select(&state, &dir.path().join("a"), cx);
    fs::write(dir.path().join("a/new.bin"), vec![b'x'; 1000]).unwrap();
    fs::write(dir.path().join("d.txt"), vec![b'x'; 1]).unwrap();

    view.update(cx, |view, cx| view.rescan_selected(cx));
    assert!(state.read_with(cx, |s, _| s.scan.as_ref().unwrap().subscan.is_some()));
    cx.simulate_resize(gpui_kit::size(px(1200.), px(750.)));
    wait_scan(&state, cx);

    state.read_with(cx, |s, _| {
        let scan = s.scan.as_ref().unwrap();
        assert_eq!(scan.status, ScanStatus::Completed);
        let tree = scan.tree.read();
        assert_eq!(tree.node(a).size, 1040);
        let d = tree.find(&dir.path().join("d.txt")).unwrap();
        assert_eq!(tree.node(d).size, 100, "el archivo hermano no se recorre");
    });
}

#[gpui_kit::test]
fn rescan_selected_does_nothing_for_a_file(cx: &mut TestAppContext) {
    let (state, view, cx) = open(cx);
    let dir = sample();
    scanned(&state, dir.path(), cx);
    select(&state, &dir.path().join("d.txt"), cx);
    view.update(cx, |view, cx| view.rescan_selected(cx));
    state.read_with(cx, |s, _| {
        assert!(s.scan.as_ref().unwrap().subscan.is_none());
        assert!(!s.is_scanning());
    });
}

#[gpui_kit::test]
fn rescan_selected_without_a_scan_does_nothing(cx: &mut TestAppContext) {
    let (state, view, cx) = open(cx);
    view.update(cx, |view, cx| view.rescan_selected(cx));
    state.read_with(cx, |s, _| assert!(s.scan.is_none()));
}

#[gpui_kit::test]
fn detail_renders_for_files_folders_and_during_a_rescan(cx: &mut TestAppContext) {
    let (state, _view, cx) = open(cx);
    let dir = sample();
    scanned(&state, dir.path(), cx);
    select(&state, &dir.path().join("d.txt"), cx);
    cx.simulate_resize(gpui_kit::size(px(1100.), px(700.)));
    let a = select(&state, &dir.path().join("a"), cx);
    cx.simulate_resize(gpui_kit::size(px(1150.), px(700.)));
    assert!(state.read_with(cx, |s, _| s.can_rescan_folder(a)));

    state.update(cx, |s, cx| s.rescan_folder(a, cx));
    assert!(!state.read_with(cx, |s, _| s.can_rescan_folder(a)));
    cx.simulate_resize(gpui_kit::size(px(1200.), px(700.)));
    wait_scan(&state, cx);
}
