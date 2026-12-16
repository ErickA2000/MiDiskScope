//! Reescaneo de una carpeta: siempre sobre un `TempDir`, sin ajustes ni historial del equipo.

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::{Entity, TestAppContext};
use midiskscope_scanner::NodeId;
use tempfile::TempDir;

use super::*;

fn write(path: impl AsRef<Path>, bytes: usize) {
    let path = path.as_ref();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![b'x'; bytes]).unwrap();
}

/// root/{a/{b/f.bin 40, g.bin 20}, c/h.bin 7, d.txt 100}
fn sample() -> TempDir {
    let dir = TempDir::new().unwrap();
    write(dir.path().join("a/b/f.bin"), 40);
    write(dir.path().join("a/g.bin"), 20);
    write(dir.path().join("c/h.bin"), 7);
    write(dir.path().join("d.txt"), 100);
    dir
}

fn new_state(cx: &mut TestAppContext) -> Entity<AppState> {
    cx.executor().allow_parking();
    cx.new(AppState::new)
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
    wait_until(cx, state, |s| !s.is_scanning());
}

fn rescan_and_wait(cx: &mut TestAppContext, state: &Entity<AppState>, id: NodeId) {
    state.update(cx, |state, cx| state.rescan_folder(id, cx));
    wait_until(cx, state, |s| !s.is_scanning());
}

fn find(cx: &mut TestAppContext, state: &Entity<AppState>, path: &Path) -> NodeId {
    state.read_with(cx, |s, _| {
        s.scan.as_ref().unwrap().tree.read().find(path).unwrap()
    })
}

fn size(cx: &mut TestAppContext, state: &Entity<AppState>, id: NodeId) -> u64 {
    state.read_with(cx, |s, _| {
        s.scan.as_ref().unwrap().tree.read().node(id).size
    })
}

fn failures(cx: &mut TestAppContext, state: &Entity<AppState>) -> Rc<RefCell<Vec<PathBuf>>> {
    let log = Rc::new(RefCell::new(Vec::new()));
    let sink = log.clone();
    cx.update(|cx| {
        cx.subscribe(state, move |_, event: &StateEvent, _| {
            if let StateEvent::ScanFailed(path, _) = event {
                sink.borrow_mut().push(path.clone());
            }
        })
        .detach();
    });
    log
}

#[gpui_kit::test]
fn cannot_rescan_without_a_scan(cx: &mut TestAppContext) {
    let state = new_state(cx);
    assert!(!state.read_with(cx, |s, _| s.can_rescan_folder(NodeId::ROOT)));
    state.update(cx, |s, cx| s.rescan_folder(NodeId::ROOT, cx));
    state.read_with(cx, |s, _| assert!(s.scan.is_none()));
}

#[gpui_kit::test]
fn cannot_rescan_while_a_scan_is_running(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), sample());
    let root = dir.path().to_owned();
    state.update(cx, |s, cx| s.start_scan(root, cx));
    assert!(!state.read_with(cx, |s, _| s.can_rescan_folder(NodeId::ROOT)));
    state.update(cx, |s, cx| s.rescan_folder(NodeId::ROOT, cx));
    state.read_with(cx, |s, _| {
        assert!(s.scan.as_ref().unwrap().subscan.is_none())
    });
}

#[gpui_kit::test]
fn can_rescan_a_folder_but_not_a_file(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), sample());
    scan_and_wait(cx, &state, dir.path());
    let folder = find(cx, &state, &dir.path().join("a"));
    let file = find(cx, &state, &dir.path().join("d.txt"));
    assert!(state.read_with(cx, |s, _| s.can_rescan_folder(folder)));
    assert!(state.read_with(cx, |s, _| s.can_rescan_folder(NodeId::ROOT)));
    assert!(!state.read_with(cx, |s, _| s.can_rescan_folder(file)));
}

#[gpui_kit::test]
fn cannot_rescan_a_removed_node(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), sample());
    scan_and_wait(cx, &state, dir.path());
    let folder = find(cx, &state, &dir.path().join("c"));
    state.read_with(cx, |s, _| {
        s.scan.as_ref().unwrap().tree.write().remove(folder);
    });
    assert!(!state.read_with(cx, |s, _| s.can_rescan_folder(folder)));
}

#[gpui_kit::test]
fn cannot_rescan_a_cancelled_scan(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), sample());
    let root = dir.path().to_owned();
    state.update(cx, |s, cx| s.start_scan(root, cx));
    state.update(cx, |s, _| s.cancel_task());
    wait_until(cx, &state, |s| !s.is_scanning());
    assert!(!state.read_with(cx, |s, _| s.can_rescan_folder(NodeId::ROOT)));
}

#[gpui_kit::test]
fn rescan_updates_the_folder_and_its_ancestors_only(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), sample());
    scan_and_wait(cx, &state, dir.path());
    let a = find(cx, &state, &dir.path().join("a"));
    let c = find(cx, &state, &dir.path().join("c"));
    write(dir.path().join("a/new.bin"), 1000);
    write(dir.path().join("c/new.bin"), 5000);

    rescan_and_wait(cx, &state, a);
    assert_eq!(size(cx, &state, a), 1060);
    assert_eq!(size(cx, &state, c), 7, "la hermana conserva su valor");
    assert_eq!(size(cx, &state, NodeId::ROOT), 1060 + 7 + 100);
    state.read_with(cx, |s, _| {
        let scan = s.scan.as_ref().unwrap();
        assert!(scan.subscan.is_none());
        assert_eq!(scan.status, ScanStatus::Completed);
        assert_eq!(scan.progress.size, 1167);
        assert_eq!(scan.progress.files, 5);
    });
}

#[gpui_kit::test]
fn rescan_keeps_the_folder_expanded_and_fixes_the_selection(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), sample());
    scan_and_wait(cx, &state, dir.path());
    let a = find(cx, &state, &dir.path().join("a"));
    let deep = find(cx, &state, &dir.path().join("a/b/f.bin"));
    state.update(cx, |s, _| {
        let scan = s.scan.as_mut().unwrap();
        scan.select(deep);
        scan.current = deep;
    });
    fs::remove_dir_all(dir.path().join("a/b")).unwrap();

    rescan_and_wait(cx, &state, a);
    state.read_with(cx, |s, _| {
        let scan = s.scan.as_ref().unwrap();
        let tree = scan.tree.read();
        assert!(!tree.is_removed(scan.selected));
        assert!(!tree.is_removed(scan.current));
        assert!(scan.expanded.contains(&a));
        assert!(scan.expanded.iter().all(|id| !tree.is_removed(*id)));
        assert!(tree.find(&dir.path().join("a/b")).is_none());
    });
}

#[gpui_kit::test]
fn deleting_is_blocked_while_a_folder_is_rescanned(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), sample());
    scan_and_wait(cx, &state, dir.path());
    let a = find(cx, &state, &dir.path().join("a"));
    assert!(state.read_with(cx, |s, _| s.can_delete()));

    state.update(cx, |s, cx| s.rescan_folder(a, cx));
    state.read_with(cx, |s, _| {
        assert!(s.is_scanning());
        assert!(!s.can_delete());
        assert!(!s.can_rescan_folder(a), "ni dos reescaneos a la vez");
        assert_eq!(s.scan.as_ref().unwrap().subscan.as_ref().unwrap().folder, a);
    });
    wait_until(cx, &state, |s| !s.is_scanning());
    assert!(state.read_with(cx, |s, _| s.can_delete()));
}

#[gpui_kit::test]
fn cancelling_a_rescan_leaves_the_tree_as_it_was(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), sample());
    scan_and_wait(cx, &state, dir.path());
    let a = find(cx, &state, &dir.path().join("a"));
    write(dir.path().join("a/new.bin"), 1000);
    let failed = failures(cx, &state);

    state.update(cx, |s, cx| s.rescan_folder(a, cx));
    state.update(cx, |s, _| s.cancel_task());
    wait_until(cx, &state, |s| !s.is_scanning());

    assert_eq!(size(cx, &state, a), 60);
    assert_eq!(size(cx, &state, NodeId::ROOT), 167);
    assert!(failed.borrow().is_empty());
    state.read_with(cx, |s, _| {
        assert_eq!(s.scan.as_ref().unwrap().status, ScanStatus::Completed);
    });
}

#[gpui_kit::test]
fn a_folder_deleted_from_disk_emits_scan_failed_with_its_path(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), sample());
    scan_and_wait(cx, &state, dir.path());
    let c = find(cx, &state, &dir.path().join("c"));
    fs::remove_dir_all(dir.path().join("c")).unwrap();
    let failed = failures(cx, &state);

    rescan_and_wait(cx, &state, c);
    assert_eq!(*failed.borrow(), [dir.path().join("c")]);
    assert_eq!(size(cx, &state, c), 7, "el árbol no cambia");
    assert!(state.read_with(cx, |s, _| s.scan.as_ref().unwrap().subscan.is_none()));
}

#[gpui_kit::test]
fn starting_a_new_scan_discards_a_running_rescan(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), sample());
    scan_and_wait(cx, &state, dir.path());
    let a = find(cx, &state, &dir.path().join("a"));
    state.update(cx, |s, cx| s.rescan_folder(a, cx));
    let cancel = state.read_with(cx, |s, _| {
        s.scan
            .as_ref()
            .unwrap()
            .subscan
            .as_ref()
            .unwrap()
            .cancel
            .clone()
    });

    scan_and_wait(cx, &state, dir.path());
    assert!(cancel.is_cancelled());
    state.read_with(cx, |s, _| {
        let scan = s.scan.as_ref().unwrap();
        assert!(scan.subscan.is_none());
        assert_eq!(scan.status, ScanStatus::Completed);
    });
}

#[gpui_kit::test]
fn rescanning_a_folder_never_touches_the_history(cx: &mut TestAppContext) {
    let (state, dir, history) = (new_state(cx), sample(), TempDir::new().unwrap());
    scan_and_wait(cx, &state, dir.path());
    let a = find(cx, &state, &dir.path().join("a"));
    let history_dir = history.path().to_owned();
    state.update(cx, |s, _| s.history_dir = Some(history_dir));

    rescan_and_wait(cx, &state, a);
    assert_eq!(fs::read_dir(history.path()).unwrap().count(), 0);

    // Control: un escaneo completo sí guarda la instantánea en ese directorio.
    scan_and_wait(cx, &state, dir.path());
    wait_until(cx, &state, |_| {
        fs::read_dir(history.path()).unwrap().count() > 0
    });
}
