//! Historial de escaneos con una carpeta de historial temporal: nunca la del equipo.

use std::fs;
use std::path::Path;

use gpui_kit::{Entity, TestAppContext};
use midiskscope_scanner::{Change, Snapshot};
use tempfile::TempDir;

use super::*;
use crate::state::ScanStatus;

const MIB: usize = 1024 * 1024;

fn write(path: impl AsRef<Path>, bytes: usize) {
    let path = path.as_ref();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![b'x'; bytes]).unwrap();
}

/// root/{big/a.bin 1,5 MiB, other/b.bin 1,5 MiB}
fn sample() -> TempDir {
    let dir = TempDir::new().unwrap();
    write(dir.path().join("big/a.bin"), MIB * 3 / 2);
    write(dir.path().join("other/b.bin"), MIB * 3 / 2);
    dir
}

fn new_state(cx: &mut TestAppContext, history: &Path) -> Entity<AppState> {
    cx.executor().allow_parking();
    let state = cx.new(AppState::new);
    state.update(cx, |state, _| state.history_dir = Some(history.to_owned()));
    state
}

fn wait_until(cx: &mut TestAppContext, state: &Entity<AppState>, done: impl Fn(&AppState) -> bool) {
    for _ in 0..10_000 {
        cx.run_until_parked();
        if state.read_with(cx, |state, _| done(state)) {
            return;
        }
        std::thread::yield_now();
    }
    panic!("la tarea no terminó");
}

fn scan_and_wait(cx: &mut TestAppContext, state: &Entity<AppState>, root: &Path) {
    let root = root.to_owned();
    state.update(cx, |state, cx| state.start_scan(root, cx));
    wait_until(cx, state, |s| {
        s.scan.as_ref().is_some_and(|s| !s.is_running())
    });
}

/// Instantáneas guardadas: los `.json.gz`, sin los archivos de la evolución (E8).
fn snapshot_files(history: &Path) -> usize {
    fs::read_dir(history).map_or(0, |entries| {
        let names = entries.flatten().map(|entry| entry.file_name());
        names
            .filter(|name| name.to_string_lossy().ends_with(".json.gz"))
            .count()
    })
}

/// Deja pasar las tareas pendientes para que un guardado que no debería ocurrir se note.
fn settle(cx: &mut TestAppContext) {
    for _ in 0..50 {
        cx.run_until_parked();
        std::thread::yield_now();
    }
}

fn history_of(cx: &mut TestAppContext, state: &Entity<AppState>) -> Option<ScanHistory> {
    state.read_with(cx, |s, _| s.scan.as_ref().and_then(|s| s.history.clone()))
}

/// Dos escaneos completos de `dir`; el segundo con `big/a.bin` más grande.
fn scan_twice(cx: &mut TestAppContext, state: &Entity<AppState>, dir: &TempDir, history: &Path) {
    scan_and_wait(cx, state, dir.path());
    wait_until(cx, state, |_| snapshot_files(history) == 1);
    settle(cx);
    write(dir.path().join("big/a.bin"), MIB * 9 / 2);
    scan_and_wait(cx, state, dir.path());
    wait_until(cx, state, |s| {
        s.scan.as_ref().is_some_and(|s| s.history.is_some())
    });
}

#[gpui_kit::test]
fn first_scan_saves_a_snapshot_and_has_no_comparison(cx: &mut TestAppContext) {
    let (dir, history) = (sample(), TempDir::new().unwrap());
    let state = new_state(cx, history.path());
    scan_and_wait(cx, &state, dir.path());
    wait_until(cx, &state, |_| snapshot_files(history.path()) == 1);
    settle(cx);
    assert!(history_of(cx, &state).is_none());
    let saved = Snapshot::load(history.path(), dir.path()).unwrap().unwrap();
    assert_eq!(saved.size, (MIB * 3) as u64);
    assert_eq!(saved.size_of("big"), Some((MIB * 3 / 2) as u64));
}

#[gpui_kit::test]
fn second_scan_compares_with_the_first(cx: &mut TestAppContext) {
    let (dir, history) = (sample(), TempDir::new().unwrap());
    let state = new_state(cx, history.path());
    scan_twice(cx, &state, &dir, history.path());
    let found = history_of(cx, &state).unwrap();
    assert_eq!(found.previous.size, (MIB * 3) as u64);
    assert_eq!(
        (found.comparison.before, found.comparison.after),
        ((MIB * 3) as u64, (MIB * 6) as u64)
    );
    assert_eq!(
        found.comparison.changes,
        [Change {
            path: "big".into(),
            before: (MIB * 3 / 2) as u64,
            after: (MIB * 9 / 2) as u64,
        }]
    );
    assert_eq!(snapshot_files(history.path()), 1, "sustituye la anterior");
}

#[gpui_kit::test]
fn a_new_scan_clears_the_previous_comparison_until_ready(cx: &mut TestAppContext) {
    let (dir, history) = (sample(), TempDir::new().unwrap());
    let state = new_state(cx, history.path());
    scan_twice(cx, &state, &dir, history.path());
    state.update(cx, |state, cx| state.start_scan(dir.path().into(), cx));
    assert!(history_of(cx, &state).is_none());
    wait_until(cx, &state, |s| !s.is_scanning());
}

#[gpui_kit::test]
fn without_a_history_dir_nothing_is_saved(cx: &mut TestAppContext) {
    let dir = sample();
    cx.executor().allow_parking();
    let state = cx.new(AppState::new);
    state.update(cx, |state, _| state.history_dir = None);
    scan_and_wait(cx, &state, dir.path());
    settle(cx);
    assert!(history_of(cx, &state).is_none());
}

#[gpui_kit::test]
fn keep_history_off_saves_nothing(cx: &mut TestAppContext) {
    let (dir, history) = (sample(), TempDir::new().unwrap());
    let state = new_state(cx, history.path());
    state.update(cx, |state, cx| state.set_keep_history(false, cx));
    scan_and_wait(cx, &state, dir.path());
    settle(cx);
    assert_eq!(snapshot_files(history.path()), 0);
    assert!(history_of(cx, &state).is_none());
}

#[gpui_kit::test]
fn disabling_history_deletes_the_folder_and_the_comparison(cx: &mut TestAppContext) {
    let (dir, scratch) = (sample(), TempDir::new().unwrap());
    let history = scratch.path().join("history");
    let state = new_state(cx, &history);
    scan_twice(cx, &state, &dir, &history);
    assert!(history.exists());

    state.update(cx, |state, cx| state.set_keep_history(false, cx));
    assert!(history_of(cx, &state).is_none());
    wait_until(cx, &state, |_| !history.exists());
    assert!(!cx.update(|cx| Settings::get(cx).keep_history));
}

#[gpui_kit::test]
fn enabling_history_keeps_what_is_there(cx: &mut TestAppContext) {
    let (dir, history) = (sample(), TempDir::new().unwrap());
    let state = new_state(cx, history.path());
    scan_and_wait(cx, &state, dir.path());
    wait_until(cx, &state, |_| snapshot_files(history.path()) == 1);
    state.update(cx, |state, cx| state.set_keep_history(true, cx));
    settle(cx);
    assert_eq!(snapshot_files(history.path()), 1);
    assert!(cx.update(|cx| Settings::get(cx).keep_history));
}

#[gpui_kit::test]
fn a_cancelled_scan_does_not_save(cx: &mut TestAppContext) {
    let (dir, history) = (sample(), TempDir::new().unwrap());
    let state = new_state(cx, history.path());
    state.update(cx, |state, cx| {
        state.start_scan(dir.path().into(), cx);
        state.cancel_task();
    });
    wait_until(cx, &state, |s| !s.is_scanning());
    settle(cx);
    let status = state.read_with(cx, |s, _| s.scan.as_ref().unwrap().status.clone());
    assert_eq!(status, ScanStatus::Cancelled);
    assert_eq!(snapshot_files(history.path()), 0);
}

#[gpui_kit::test]
fn scan_skips_the_excluded_folders_from_the_settings(cx: &mut TestAppContext) {
    let (dir, history) = (sample(), TempDir::new().unwrap());
    let state = new_state(cx, history.path());
    let skipped = dir.path().join("other");
    cx.update(|cx| Settings::update(cx, |s| assert!(s.exclude(skipped.clone()))));
    scan_and_wait(cx, &state, dir.path());
    state.read_with(cx, |state, _| {
        let tree = state.scan.as_ref().unwrap().tree.read();
        assert!(tree.find(&dir.path().join("big/a.bin")).is_some());
        assert!(tree.find(&skipped.join("b.bin")).is_none());
        assert_eq!(
            tree.node(midiskscope_scanner::NodeId::ROOT).size,
            (MIB * 3 / 2) as u64
        );
    });
}

mod timeline;
