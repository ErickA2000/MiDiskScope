//! Los escaneos y borrados trabajan solo dentro de un `TempDir`.

use std::cell::RefCell;
use std::fs;
use std::path::Path;
use std::rc::Rc;

use gpui_kit::{Entity, TestAppContext};
use tempfile::TempDir;

use super::*;

fn write(path: impl AsRef<Path>, bytes: usize) {
    let path = path.as_ref();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![b'x'; bytes]).unwrap();
}

/// root/{a/{b/f.bin 40, g.bin 20}, c.txt 100}
fn sample() -> TempDir {
    let dir = TempDir::new().unwrap();
    write(dir.path().join("a/b/f.bin"), 40);
    write(dir.path().join("a/g.bin"), 20);
    write(dir.path().join("c.txt"), 100);
    dir
}

fn new_state(cx: &mut TestAppContext) -> Entity<AppState> {
    // Los escaneos corren en hilos reales: el ejecutor de pruebas debe poder esperarlos.
    cx.executor().allow_parking();
    cx.new(AppState::new)
}

fn events(cx: &mut TestAppContext, state: &Entity<AppState>) -> Rc<RefCell<Vec<String>>> {
    let log = Rc::new(RefCell::new(Vec::new()));
    let sink = log.clone();
    cx.update(|cx| {
        cx.subscribe(state, move |_, event: &StateEvent, _| {
            sink.borrow_mut().push(match event {
                StateEvent::Navigate(_) => "navigate".to_owned(),
                StateEvent::ScanFailed(_, message) => format!("failed:{message}"),
                StateEvent::Deleted(report, _) => {
                    format!("deleted:{}:{}", report.done.len(), report.failed.len())
                }
                StateEvent::Cleaned => "cleaned".to_owned(),
                StateEvent::DockerRemoved(report) => format!("docker:{}", report.removed.len()),
                StateEvent::NodeCacheCleaned(cleaned) => {
                    format!(
                        "node-cache:{}:{}",
                        cleaned.kind.name(),
                        cleaned.result.is_ok()
                    )
                }
                StateEvent::UninstallerFailed(name, _) => format!("uninstaller:{name}"),
            });
        })
        .detach();
    });
    log
}

/// Deja correr las tareas hasta que `done` se cumpla. Acotado: nunca espera indefinidamente.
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

fn id_of(cx: &mut TestAppContext, state: &Entity<AppState>, path: &Path) -> NodeId {
    state.read_with(cx, |state, _| {
        let scan = state.scan.as_ref().unwrap();
        let id = scan.tree.read().find(path);
        id.unwrap_or_else(|| panic!("{} no está en el árbol", path.display()))
    })
}

fn root_size(cx: &mut TestAppContext, state: &Entity<AppState>) -> u64 {
    state.read_with(cx, |s, _| {
        s.scan.as_ref().unwrap().tree.read().node(NodeId::ROOT).size
    })
}

#[gpui_kit::test]
fn new_state_has_no_scan_and_can_not_preview(cx: &mut TestAppContext) {
    let state = new_state(cx);
    cx.run_until_parked();
    state.read_with(cx, |state, _| {
        assert!(state.scan.is_none() && !state.is_scanning());
        assert!(state.can_delete());
        assert_eq!(state.freed, 0);
        assert!(state.preview(NodeId::ROOT).is_none());
        assert!(
            state.drives.is_some(),
            "las unidades se leen en segundo plano"
        );
    });
}

#[gpui_kit::test]
fn fast_ntfs_on_a_plain_folder_records_the_fallback(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), sample());
    cx.update(|cx| Settings::update(cx, |s| s.fast_ntfs = true));
    scan_and_wait(cx, &state, dir.path());
    state.read_with(cx, |state, _| {
        let scan = state.scan.as_ref().unwrap();
        assert_eq!(scan.status, ScanStatus::Completed);
        assert_eq!(scan.fast_fallback, Some(FastFallback::NotWholeDrive));
    });
}

#[gpui_kit::test]
fn normal_scan_records_no_fallback(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), sample());
    cx.update(|cx| Settings::update(cx, |s| s.fast_ntfs = false));
    scan_and_wait(cx, &state, dir.path());
    state.read_with(cx, |state, _| {
        assert_eq!(state.scan.as_ref().unwrap().fast_fallback, None);
    });
}

#[gpui_kit::test]
fn start_scan_runs_until_completed_with_the_totals(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), sample());
    let before = state.read_with(cx, |s, _| s.revision());
    scan_and_wait(cx, &state, dir.path());
    state.read_with(cx, |state, _| {
        let scan = state.scan.as_ref().unwrap();
        assert_eq!(scan.status, ScanStatus::Completed);
        assert_eq!(scan.root, dir.path());
        assert_eq!((scan.progress.files, scan.progress.size), (3, 160));
        assert!(scan.finished_at.is_some());
        assert_eq!(scan.current, NodeId::ROOT);
        assert!(scan.expanded.contains(&NodeId::ROOT));
        assert!(!scan.insights.largest.is_empty());
        assert!(state.revision() > before);
    });
}

#[gpui_kit::test]
fn can_not_delete_or_preview_while_scanning(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), sample());
    state.update(cx, |state, cx| state.start_scan(dir.path().into(), cx));
    state.read_with(cx, |state, _| {
        assert!(state.is_scanning());
        assert!(!state.can_delete());
        assert!(state.preview(NodeId::ROOT).is_none());
        assert!(state.scan.as_ref().unwrap().live_progress().elapsed >= Default::default());
    });
    wait_until(cx, &state, |s| !s.is_scanning());
    state.read_with(cx, |state, _| assert!(state.can_delete()));
}

#[gpui_kit::test]
fn delete_is_ignored_while_a_scan_is_running(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), sample());
    let victim = dir.path().join("c.txt");
    state.update(cx, |state, cx| {
        state.start_scan(dir.path().into(), cx);
        let plan = CleanPlan {
            items: vec![CleanItem {
                path: victim.clone(),
                size: 100,
            }],
            excluded: Vec::new(),
        };
        state.delete(plan, DeleteMode::Permanent, cx);
        assert!(state.deleting.is_none());
    });
    wait_until(cx, &state, |s| !s.is_scanning());
    assert!(victim.exists());
    assert_eq!(state.read_with(cx, |s, _| s.freed), 0);
}

#[gpui_kit::test]
fn cancel_task_before_the_scan_starts_ends_cancelled(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), sample());
    state.update(cx, |state, cx| {
        state.start_scan(dir.path().into(), cx);
        state.cancel_task();
    });
    wait_until(cx, &state, |s| !s.is_scanning());
    let status = state.read_with(cx, |s, _| s.scan.as_ref().unwrap().status.clone());
    assert_eq!(status, ScanStatus::Cancelled);
}

#[gpui_kit::test]
fn scanning_a_missing_folder_fails_and_emits_an_event(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), TempDir::new().unwrap());
    let log = events(cx, &state);
    scan_and_wait(cx, &state, &dir.path().join("no-existe"));
    let status = state.read_with(cx, |s, _| s.scan.as_ref().unwrap().status.clone());
    assert!(matches!(status, ScanStatus::Failed(ref m) if !m.is_empty()));
    let log = log.borrow();
    assert_eq!(log.iter().filter(|e| e.starts_with("failed:")).count(), 1);
}

#[gpui_kit::test]
fn rescan_replaces_the_scan_and_sees_new_files(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), sample());
    scan_and_wait(cx, &state, dir.path());
    assert_eq!(root_size(cx, &state), 160);
    write(dir.path().join("new.bin"), 1000);
    state.update(cx, |state, cx| state.rescan(cx));
    wait_until(cx, &state, |s| {
        s.scan.as_ref().is_some_and(|s| !s.is_running())
    });
    assert_eq!(root_size(cx, &state), 1160);
}

#[gpui_kit::test]
fn rescan_without_a_previous_scan_does_nothing(cx: &mut TestAppContext) {
    let state = new_state(cx);
    state.update(cx, |state, cx| state.rescan(cx));
    state.read_with(cx, |state, _| assert!(state.scan.is_none()));
}

#[gpui_kit::test]
fn navigation_without_a_scan_is_a_no_op(cx: &mut TestAppContext) {
    let state = new_state(cx);
    state.update(cx, |state, cx| {
        state.select(NodeId::ROOT, cx);
        state.enter(NodeId::ROOT, cx);
        state.go_up(cx);
        state.set_expanded(NodeId::ROOT, false, cx);
    });
    state.read_with(cx, |state, _| assert!(state.scan.is_none()));
}

#[gpui_kit::test]
fn select_expands_ancestors_and_keeps_the_selection_visible(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), sample());
    scan_and_wait(cx, &state, dir.path());
    let (a, b, f) = (
        id_of(cx, &state, &dir.path().join("a")),
        id_of(cx, &state, &dir.path().join("a/b")),
        id_of(cx, &state, &dir.path().join("a/b/f.bin")),
    );
    state.update(cx, |state, cx| state.select(f, cx));
    state.read_with(cx, |state, _| {
        let scan = state.scan.as_ref().unwrap();
        assert_eq!(scan.selected, f);
        assert!(scan.expanded.contains(&a) && scan.expanded.contains(&b));
        // La raíz ya contiene lo seleccionado: el treemap no cambia.
        assert_eq!(scan.current, NodeId::ROOT);
    });
}

#[gpui_kit::test]
fn select_outside_the_current_folder_moves_the_treemap_to_its_parent(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), sample());
    scan_and_wait(cx, &state, dir.path());
    let b = id_of(cx, &state, &dir.path().join("a/b"));
    let c = id_of(cx, &state, &dir.path().join("c.txt"));
    state.update(cx, |state, cx| {
        state.enter(b, cx);
        state.select(c, cx);
    });
    state.read_with(cx, |state, _| {
        let scan = state.scan.as_ref().unwrap();
        assert_eq!((scan.current, scan.selected), (NodeId::ROOT, c));
    });
}

#[gpui_kit::test]
fn select_inside_the_current_folder_does_not_change_it(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), sample());
    scan_and_wait(cx, &state, dir.path());
    let a = id_of(cx, &state, &dir.path().join("a"));
    let f = id_of(cx, &state, &dir.path().join("a/b/f.bin"));
    state.update(cx, |state, cx| {
        state.enter(a, cx);
        state.select(f, cx);
    });
    state.read_with(cx, |state, _| {
        let scan = state.scan.as_ref().unwrap();
        assert_eq!((scan.current, scan.selected), (a, f));
    });
}

#[gpui_kit::test]
fn enter_a_folder_shows_it_and_enter_a_file_shows_its_parent(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), sample());
    scan_and_wait(cx, &state, dir.path());
    let a = id_of(cx, &state, &dir.path().join("a"));
    let b = id_of(cx, &state, &dir.path().join("a/b"));
    let f = id_of(cx, &state, &dir.path().join("a/b/f.bin"));

    state.update(cx, |state, cx| state.enter(a, cx));
    state.read_with(cx, |state, _| {
        let scan = state.scan.as_ref().unwrap();
        assert_eq!((scan.current, scan.selected), (a, a));
        assert!(scan.expanded.contains(&a));
    });
    state.update(cx, |state, cx| state.enter(f, cx));
    state.read_with(cx, |state, _| {
        let scan = state.scan.as_ref().unwrap();
        assert_eq!((scan.current, scan.selected), (b, f));
    });
}

#[gpui_kit::test]
fn go_up_moves_to_the_parent_selecting_where_it_came_from(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), sample());
    scan_and_wait(cx, &state, dir.path());
    let a = id_of(cx, &state, &dir.path().join("a"));
    let b = id_of(cx, &state, &dir.path().join("a/b"));
    state.update(cx, |state, cx| {
        state.enter(b, cx);
        state.go_up(cx);
    });
    state.read_with(cx, |state, _| {
        let scan = state.scan.as_ref().unwrap();
        assert_eq!((scan.current, scan.selected), (a, b));
    });
    state.update(cx, |state, cx| {
        state.go_up(cx);
        state.go_up(cx); // ya en la raíz
    });
    state.read_with(cx, |state, _| {
        assert_eq!(state.scan.as_ref().unwrap().current, NodeId::ROOT);
    });
}

#[gpui_kit::test]
fn set_expanded_adds_and_removes_folders(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), sample());
    scan_and_wait(cx, &state, dir.path());
    let a = id_of(cx, &state, &dir.path().join("a"));
    let expanded = |cx: &mut TestAppContext| {
        state.read_with(cx, |s, _| s.scan.as_ref().unwrap().expanded.contains(&a))
    };
    state.update(cx, |state, cx| state.set_expanded(a, true, cx));
    assert!(expanded(cx));
    state.update(cx, |state, cx| state.set_expanded(a, false, cx));
    assert!(!expanded(cx));
}

#[gpui_kit::test]
fn preview_of_the_root_is_none_and_of_a_child_carries_path_and_size(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), sample());
    scan_and_wait(cx, &state, dir.path());
    let a = id_of(cx, &state, &dir.path().join("a"));
    state.read_with(cx, |state, _| {
        assert!(state.preview(NodeId::ROOT).is_none());
        let plan = state.preview(a).unwrap();
        assert_eq!(
            plan.items,
            vec![CleanItem {
                path: dir.path().join("a"),
                size: 60
            }]
        );
        assert!(plan.excluded.is_empty());
    });
}

#[gpui_kit::test]
fn is_protected_flags_system_paths_only(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), TempDir::new().unwrap());
    state.read_with(cx, |state, _| {
        assert!(state.is_protected(Path::new("/usr/bin")));
        assert!(state.is_protected(&state.home));
        assert!(state.is_protected(Path::new("relativa")));
        assert!(!state.is_protected(&dir.path().join("algo")));
    });
}

#[gpui_kit::test]
fn permanent_delete_updates_the_tree_freed_and_selection(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), sample());
    let log = events(cx, &state);
    scan_and_wait(cx, &state, dir.path());
    let a = id_of(cx, &state, &dir.path().join("a"));
    let f = id_of(cx, &state, &dir.path().join("a/b/f.bin"));
    state.update(cx, |state, cx| state.select(f, cx));
    let revision = state.read_with(cx, |s, _| s.revision());

    let plan = state.read_with(cx, |s, _| s.preview(a)).unwrap();
    state.update(cx, |state, cx| {
        state.delete(plan, DeleteMode::Permanent, cx);
        assert!(state.deleting.is_some());
        assert!(!state.can_delete());
    });
    wait_until(cx, &state, |s| s.deleting.is_none());

    assert!(!dir.path().join("a").exists());
    assert!(dir.path().join("c.txt").exists());
    state.read_with(cx, |state, _| {
        assert_eq!(state.freed, 60);
        assert!(state.revision() > revision);
        let scan = state.scan.as_ref().unwrap();
        let tree = scan.tree.read();
        assert_eq!(tree.node(NodeId::ROOT).size, 100);
        assert_eq!(tree.node(NodeId::ROOT).files, 1);
        assert!(tree.is_removed(a) && tree.is_removed(f));
        assert_eq!(tree.find(&dir.path().join("a")), None);
        // La selección y la carpeta mostrada vuelven al ancestro que sigue existiendo.
        assert_eq!((scan.selected, scan.current), (NodeId::ROOT, NodeId::ROOT));
        assert!(!scan.expanded.contains(&a));
        assert!(scan.insights.largest.iter().all(|id| !tree.is_removed(*id)));
    });
    assert_eq!(*log.borrow(), ["deleted:1:0"]);
}

#[gpui_kit::test]
fn failed_delete_leaves_the_tree_and_freed_untouched(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), sample());
    let log = events(cx, &state);
    scan_and_wait(cx, &state, dir.path());
    // El archivo desaparece fuera de la aplicación antes de confirmar el borrado.
    let path = dir.path().join("c.txt");
    let plan = state
        .read_with(cx, |s, _| {
            let id = s.scan.as_ref().unwrap().tree.read().find(&path).unwrap();
            s.preview(id)
        })
        .unwrap();
    fs::remove_file(&path).unwrap();

    state.update(cx, |state, cx| {
        state.delete(plan, DeleteMode::Permanent, cx)
    });
    wait_until(cx, &state, |s| s.deleting.is_none());

    assert_eq!(state.read_with(cx, |s, _| s.freed), 0);
    assert_eq!(root_size(cx, &state), 160);
    assert_eq!(*log.borrow(), ["deleted:0:1"]);
}

#[gpui_kit::test]
fn empty_plan_does_not_start_a_delete(cx: &mut TestAppContext) {
    let (state, dir) = (new_state(cx), sample());
    scan_and_wait(cx, &state, dir.path());
    state.update(cx, |state, cx| {
        state.delete(CleanPlan::default(), DeleteMode::Permanent, cx);
        assert!(state.deleting.is_none());
    });
}
