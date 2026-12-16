//! Duplicados en `AppState`: selección, plan de borrado y búsqueda de extremo a extremo. Los
//! archivos viven en un `TempDir` y nunca se toca nada más del equipo.

use std::fs;
use std::path::Path;

use gpui_kit::{Entity, TestAppContext};
use midiskscope_cleaner::{CleanItem, DeleteMode};
use midiskscope_scanner::DuplicateFile;
use tempfile::TempDir;

use super::*;

const MIB: usize = 1024 * 1024;

fn put(dir: &Path, name: &str, fill: u8, size: usize) -> PathBuf {
    let path = dir.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, vec![fill; size]).unwrap();
    path
}

fn new_state(cx: &mut TestAppContext) -> Entity<AppState> {
    // La búsqueda y el escaneo corren en hilos reales: el ejecutor debe poder esperarlos.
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
    wait_until(cx, state, |s| {
        s.scan.as_ref().is_some_and(|s| !s.is_running())
    });
}

fn search_and_wait(cx: &mut TestAppContext, state: &Entity<AppState>) {
    state.update(cx, |state, cx| state.find_duplicates(cx));
    wait_until(cx, state, |s| {
        s.duplicates.search.is_none() && s.duplicates.groups.is_some()
    });
}

fn file(path: &str, modified: i64) -> DuplicateFile {
    DuplicateFile {
        path: PathBuf::from(path),
        modified,
    }
}

fn group(size: u64, files: Vec<DuplicateFile>) -> DuplicateGroup {
    DuplicateGroup { size, files }
}

/// Estado con grupos puestos a mano, sin escanear nada.
fn with_groups(cx: &mut TestAppContext, groups: Vec<DuplicateGroup>) -> Entity<AppState> {
    let state = new_state(cx);
    state.update(cx, |state, _| {
        state.duplicates.groups = Some(Arc::new(groups));
    });
    state
}

fn selected(cx: &mut TestAppContext, state: &Entity<AppState>) -> Vec<String> {
    state.read_with(cx, |s, _| {
        let mut paths: Vec<_> = s
            .duplicates
            .selected
            .iter()
            .map(|p| p.display().to_string())
            .collect();
        paths.sort();
        paths
    })
}

// --- DuplicatesState sin GPUI ---

#[test]
fn a_new_state_has_nothing() {
    let state = DuplicatesState::default();
    assert!(state.groups.is_none() && state.search.is_none());
    assert_eq!(state.selected_count(), 0);
    assert_eq!(state.selected_size(), 0);
    assert_eq!(state.reclaimable(), 0);
    assert!(!state.can_select(Path::new("/x")));
}

#[test]
fn a_path_outside_every_group_cannot_be_selected() {
    let state = DuplicatesState {
        groups: Some(Arc::new(vec![group(
            10,
            vec![file("/a", 1), file("/b", 1)],
        )])),
        ..Default::default()
    };
    assert!(!state.can_select(Path::new("/other")));
    assert!(state.can_select(Path::new("/a")));
}

#[test]
fn the_last_unselected_copy_of_a_group_cannot_be_selected() {
    let mut state = DuplicatesState {
        groups: Some(Arc::new(vec![group(
            10,
            vec![file("/a", 1), file("/b", 1), file("/c", 1)],
        )])),
        ..Default::default()
    };
    state.selected.insert("/a".into());
    assert!(state.can_select(Path::new("/b")));
    state.selected.insert("/b".into());
    assert!(
        !state.can_select(Path::new("/c")),
        "es la última sin marcar"
    );
    assert!(
        state.can_select(Path::new("/a")),
        "desmarcar siempre se puede"
    );
}

#[test]
fn selected_size_and_reclaimable_count_per_group() {
    let mut state = DuplicatesState {
        groups: Some(Arc::new(vec![
            group(100, vec![file("/a", 1), file("/b", 1), file("/c", 1)]),
            group(7, vec![file("/d", 1), file("/e", 1)]),
        ])),
        ..Default::default()
    };
    assert_eq!(state.reclaimable(), 200 + 7);
    state
        .selected
        .extend(["/a".into(), "/b".into(), "/e".into()]);
    assert_eq!(state.selected_count(), 3);
    assert_eq!(state.selected_size(), 100 * 2 + 7);
}

#[test]
fn forget_drops_removed_files_selection_and_groups_left_with_one_copy() {
    let mut state = DuplicatesState {
        groups: Some(Arc::new(vec![
            group(100, vec![file("/a", 1), file("/b", 1), file("/c", 1)]),
            group(7, vec![file("/d", 1), file("/e", 1)]),
        ])),
        ..Default::default()
    };
    state
        .selected
        .extend(["/a".into(), "/d".into(), "/b".into()]);
    let removed: HashSet<&Path> = [Path::new("/a"), Path::new("/d")].into();
    state.forget(&removed);
    let groups = state.groups.clone().unwrap();
    assert_eq!(groups.len(), 1, "el de /d y /e se quedó con una copia");
    assert_eq!(groups[0].files.len(), 2);
    assert_eq!(state.selected.len(), 1);
    assert!(state.is_selected(Path::new("/b")));
}

#[test]
fn forget_without_results_does_nothing() {
    let mut state = DuplicatesState::default();
    state.selected.insert("/a".into());
    state.forget(&HashSet::from([Path::new("/a")]));
    assert!(state.groups.is_none());
    assert_eq!(state.selected_count(), 1);
}

#[test]
fn clear_forgets_results_and_selection_and_cancels_the_search() {
    let mut state = DuplicatesState {
        groups: Some(Arc::new(Vec::new())),
        ..Default::default()
    };
    state.selected.insert("/a".into());
    let cancel = CancelToken::new();
    state.search = Some(DuplicateSearch {
        cancel: cancel.clone(),
        id: 1,
        done: Arc::default(),
        total: Arc::default(),
    });
    state.clear();
    assert!(state.groups.is_none() && state.search.is_none());
    assert_eq!(state.selected_count(), 0);
    assert!(cancel.is_cancelled());
}

#[test]
fn search_progress_reads_the_shared_counters() {
    let search = DuplicateSearch {
        cancel: CancelToken::new(),
        id: 1,
        done: Arc::new(AtomicUsize::new(3)),
        total: Arc::new(AtomicUsize::new(9)),
    };
    assert_eq!(search.progress(), (3, 9));
}

// --- selección en AppState ---

#[gpui_kit::test]
fn marking_every_copy_of_a_group_is_refused(cx: &mut TestAppContext) {
    let state = with_groups(cx, vec![group(10, vec![file("/a", 1), file("/b", 1)])]);
    for (path, checked) in [("/a", true), ("/b", true)] {
        state.update(cx, |s, cx| {
            s.set_duplicate_selected(path.into(), checked, cx)
        });
    }
    assert_eq!(selected(cx, &state), ["/a"]);
    state.update(cx, |s, cx| s.set_duplicate_selected("/a".into(), false, cx));
    assert!(selected(cx, &state).is_empty());
    // Ahora se puede marcar la otra.
    state.update(cx, |s, cx| s.set_duplicate_selected("/b".into(), true, cx));
    assert_eq!(selected(cx, &state), ["/b"]);
}

#[gpui_kit::test]
fn selecting_copies_keeps_the_oldest_of_each_group(cx: &mut TestAppContext) {
    let state = with_groups(
        cx,
        vec![
            group(10, vec![file("/a", 300), file("/b", 100), file("/c", 200)]),
            group(5, vec![file("/d", 50), file("/e", 60)]),
        ],
    );
    state.update(cx, |s, cx| s.select_duplicate_copies(cx));
    assert_eq!(selected(cx, &state), ["/a", "/c", "/e"]);
}

#[gpui_kit::test]
fn on_equal_dates_the_shortest_path_is_kept(cx: &mut TestAppContext) {
    let state = with_groups(
        cx,
        vec![group(
            10,
            vec![
                file("/long/folder/copy", 1),
                file("/a", 1),
                file("/medium/x", 1),
            ],
        )],
    );
    state.update(cx, |s, cx| s.select_duplicate_copies(cx));
    assert_eq!(selected(cx, &state), ["/long/folder/copy", "/medium/x"]);
}

#[gpui_kit::test]
fn on_equal_date_and_length_the_first_path_is_kept(cx: &mut TestAppContext) {
    let state = with_groups(cx, vec![group(10, vec![file("/b", 1), file("/a", 1)])]);
    state.update(cx, |s, cx| s.select_duplicate_copies(cx));
    assert_eq!(selected(cx, &state), ["/b"]);
}

#[gpui_kit::test]
fn selecting_copies_replaces_a_previous_selection_and_never_marks_a_whole_group(
    cx: &mut TestAppContext,
) {
    let state = with_groups(cx, vec![group(10, vec![file("/a", 1), file("/b", 2)])]);
    state.update(cx, |s, cx| s.set_duplicate_selected("/a".into(), true, cx));
    state.update(cx, |s, cx| s.select_duplicate_copies(cx));
    assert_eq!(selected(cx, &state), ["/b"]);
    state.update(cx, |s, cx| s.clear_duplicate_selection(cx));
    assert!(selected(cx, &state).is_empty());
}

#[gpui_kit::test]
fn selecting_copies_without_results_does_nothing(cx: &mut TestAppContext) {
    let state = new_state(cx);
    state.update(cx, |s, cx| s.select_duplicate_copies(cx));
    assert!(selected(cx, &state).is_empty());
}

// --- plan de borrado ---

fn plan_paths(cx: &mut TestAppContext, state: &Entity<AppState>) -> (Vec<String>, Vec<String>) {
    let plan = state.read_with(cx, |s, _| s.duplicates_plan());
    let names = |items: Vec<CleanItem>| {
        let mut names: Vec<_> = items.iter().map(|i| i.path.display().to_string()).collect();
        names.sort();
        names
    };
    (names(plan.items), names(plan.excluded))
}

#[gpui_kit::test]
fn the_plan_has_the_marked_copies_with_the_group_size(cx: &mut TestAppContext) {
    let state = with_groups(
        cx,
        vec![group(
            10,
            vec![file("/tmp/a", 1), file("/tmp/b", 1), file("/tmp/c", 1)],
        )],
    );
    state.update(cx, |s, cx| s.select_duplicate_copies(cx));
    let plan = state.read_with(cx, |s, _| s.duplicates_plan());
    assert_eq!(plan.items.len(), 2);
    assert_eq!(plan.total_size(), 20);
    assert!(plan.excluded.is_empty());
}

#[gpui_kit::test]
fn the_plan_never_includes_every_copy_even_if_all_are_marked(cx: &mut TestAppContext) {
    let state = with_groups(
        cx,
        vec![group(
            10,
            vec![file("/tmp/a", 1), file("/tmp/b", 1), file("/tmp/c", 1)],
        )],
    );
    // Se fuerza lo que la interfaz impide: todas marcadas.
    state.update(cx, |s, _| {
        s.duplicates
            .selected
            .extend(["/tmp/a", "/tmp/b", "/tmp/c"].map(PathBuf::from));
    });
    let (items, _) = plan_paths(cx, &state);
    assert_eq!(items.len(), 2);
}

#[gpui_kit::test]
fn the_plan_of_an_empty_selection_is_empty(cx: &mut TestAppContext) {
    let state = with_groups(
        cx,
        vec![group(10, vec![file("/tmp/a", 1), file("/tmp/b", 1)])],
    );
    let (items, excluded) = plan_paths(cx, &state);
    assert!(items.is_empty() && excluded.is_empty());
    let state = new_state(cx);
    assert!(plan_paths(cx, &state).0.is_empty());
}

#[gpui_kit::test]
fn protected_files_go_to_excluded_instead_of_items(cx: &mut TestAppContext) {
    let state = with_groups(
        cx,
        vec![group(
            10,
            vec![
                file("/usr/share/dup", 1),
                file("/etc/dup", 1),
                file("/tmp/keep", 0),
            ],
        )],
    );
    state.update(cx, |s, cx| s.select_duplicate_copies(cx));
    let (items, excluded) = plan_paths(cx, &state);
    assert!(items.is_empty(), "{items:?}");
    assert_eq!(excluded, ["/etc/dup", "/usr/share/dup"]);
}

// Búsqueda y borrado de extremo a extremo.
mod disk;
