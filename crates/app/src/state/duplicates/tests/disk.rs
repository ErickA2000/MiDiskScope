//! Búsqueda y borrado de duplicados sobre carpetas temporales reales.

use midiskscope_core::ProtectedPaths;

use super::*;

/// a/one y b/one iguales; c/other del mismo tamaño pero distinto; small1/small2 iguales y
/// pequeños (bajo el mínimo).
fn sample() -> TempDir {
    let dir = TempDir::new().unwrap();
    put(dir.path(), "a/one.bin", 1, MIB);
    put(dir.path(), "b/one.bin", 1, MIB);
    put(dir.path(), "c/other.bin", 2, MIB);
    put(dir.path(), "small1.bin", 3, 1000);
    put(dir.path(), "small2.bin", 3, 1000);
    dir
}

#[gpui_kit::test]
fn finding_duplicates_reports_only_real_copies_above_the_minimum(cx: &mut TestAppContext) {
    let (dir, state) = (sample(), new_state(cx));
    assert!(
        !state.read_with(cx, |s, _| s.can_find_duplicates()),
        "sin escaneo"
    );
    scan_and_wait(cx, &state, dir.path());
    assert!(state.read_with(cx, |s, _| s.can_find_duplicates()));
    search_and_wait(cx, &state);
    state.read_with(cx, |s, _| {
        let groups = s.duplicates.groups.clone().unwrap();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].size, MIB as u64);
        let paths: Vec<_> = groups[0].files.iter().map(|f| f.path.clone()).collect();
        assert_eq!(
            paths,
            [dir.path().join("a/one.bin"), dir.path().join("b/one.bin")]
        );
        assert_eq!(s.duplicates.reclaimable(), MIB as u64);
        assert_eq!(s.duplicates.revision, s.revision());
        assert!(!s.can_find_duplicates() || s.duplicates.search.is_none());
    });
}

#[gpui_kit::test]
fn a_folder_without_copies_gives_an_empty_result_not_none(cx: &mut TestAppContext) {
    let (dir, state) = (TempDir::new().unwrap(), new_state(cx));
    put(dir.path(), "a.bin", 1, MIB);
    put(dir.path(), "b.bin", 2, MIB);
    scan_and_wait(cx, &state, dir.path());
    search_and_wait(cx, &state);
    let groups = state.read_with(cx, |s, _| s.duplicates.groups.clone());
    assert_eq!(groups.map(|g| g.len()), Some(0));
}

#[gpui_kit::test]
fn nothing_is_searched_while_scanning_or_without_a_scan(cx: &mut TestAppContext) {
    let (dir, state) = (sample(), new_state(cx));
    state.update(cx, |s, cx| s.find_duplicates(cx));
    assert!(state.read_with(cx, |s, _| s.duplicates.search.is_none()));
    let root = dir.path().to_owned();
    state.update(cx, |s, cx| s.start_scan(root, cx));
    assert!(!state.read_with(cx, |s, _| s.can_find_duplicates()));
    state.update(cx, |s, cx| s.find_duplicates(cx));
    assert!(state.read_with(cx, |s, _| s.duplicates.search.is_none()));
    wait_until(cx, &state, |s| !s.is_scanning());
}

#[gpui_kit::test]
fn a_new_scan_clears_the_results_and_the_selection(cx: &mut TestAppContext) {
    let (dir, state) = (sample(), new_state(cx));
    scan_and_wait(cx, &state, dir.path());
    search_and_wait(cx, &state);
    state.update(cx, |s, cx| s.select_duplicate_copies(cx));
    assert_eq!(selected(cx, &state).len(), 1);
    let root = dir.path().to_owned();
    state.update(cx, |s, cx| s.start_scan(root, cx));
    state.read_with(cx, |s, _| {
        assert!(s.duplicates.groups.is_none());
        assert_eq!(s.duplicates.selected_count(), 0);
    });
    wait_until(cx, &state, |s| !s.is_scanning());
}

#[gpui_kit::test]
fn cancelling_the_task_cancels_the_search_and_leaves_no_results(cx: &mut TestAppContext) {
    let (dir, state) = (sample(), new_state(cx));
    scan_and_wait(cx, &state, dir.path());
    state.update(cx, |s, cx| {
        s.find_duplicates(cx);
        assert!(s.duplicates.search.is_some());
        s.cancel_task();
        assert!(s.duplicates.search.as_ref().unwrap().cancel.is_cancelled());
    });
    wait_until(cx, &state, |s| s.duplicates.search.is_none());
    assert!(state.read_with(cx, |s, _| s.duplicates.groups.is_none()));
    // Se puede volver a buscar.
    search_and_wait(cx, &state);
    assert_eq!(
        state.read_with(cx, |s, _| s.duplicates.groups.as_ref().map(|g| g.len())),
        Some(1)
    );
}

#[gpui_kit::test]
fn deleting_the_copies_leaves_the_original_and_no_groups(cx: &mut TestAppContext) {
    let (dir, state) = (TempDir::new().unwrap(), new_state(cx));
    for name in ["a.bin", "b.bin", "c.bin"] {
        put(dir.path(), name, 1, MIB);
    }
    put(dir.path(), "x.bin", 2, MIB + 1);
    put(dir.path(), "y.bin", 2, MIB + 1);
    scan_and_wait(cx, &state, dir.path());
    search_and_wait(cx, &state);
    assert_eq!(
        state.read_with(cx, |s, _| s.duplicates.groups.as_ref().map(|g| g.len())),
        Some(2)
    );
    state.update(cx, |s, cx| s.select_duplicate_copies(cx));
    let plan = state.read_with(cx, |s, _| s.duplicates_plan());
    assert_eq!(plan.items.len(), 3, "dos de a/b/c y una de x/y");
    state.update(cx, |s, cx| s.delete(plan, DeleteMode::Permanent, cx));
    wait_until(cx, &state, |s| s.deleting.is_none());
    let remaining: Vec<_> = fs::read_dir(dir.path()).unwrap().flatten().collect();
    assert_eq!(remaining.len(), 2, "queda una copia de cada grupo");
    state.read_with(cx, |s, _| {
        assert_eq!(s.duplicates.groups.as_ref().map(|g| g.len()), Some(0));
        assert_eq!(s.duplicates.selected_count(), 0);
        assert_eq!(s.duplicates.revision, s.revision(), "sigue al día");
    });
}

#[gpui_kit::test]
fn deleting_part_of_a_group_keeps_the_rest_of_it(cx: &mut TestAppContext) {
    let (dir, state) = (TempDir::new().unwrap(), new_state(cx));
    for name in ["a.bin", "b.bin", "c.bin"] {
        put(dir.path(), name, 1, MIB);
    }
    scan_and_wait(cx, &state, dir.path());
    search_and_wait(cx, &state);
    let victim = dir.path().join("b.bin");
    state.update(cx, |s, cx| {
        s.set_duplicate_selected(victim.clone(), true, cx)
    });
    let plan = state.read_with(cx, |s, _| s.duplicates_plan());
    state.update(cx, |s, cx| s.delete(plan, DeleteMode::Permanent, cx));
    wait_until(cx, &state, |s| s.deleting.is_none());
    assert!(!victim.exists());
    state.read_with(cx, |s, _| {
        let groups = s.duplicates.groups.clone().unwrap();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].files.len(), 2);
        assert_eq!(s.duplicates.reclaimable(), MIB as u64);
    });
}

#[gpui_kit::test]
fn results_are_outdated_when_the_tree_changes_for_another_reason(cx: &mut TestAppContext) {
    let (dir, state) = (sample(), new_state(cx));
    scan_and_wait(cx, &state, dir.path());
    search_and_wait(cx, &state);
    // Un borrado de algo que no está en los grupos cambia el árbol: los grupos pueden estar
    // desfasados y la vista lo avisa comparando revisiones.
    let other = dir.path().join("c/other.bin");
    let plan = midiskscope_cleaner::preview(
        vec![CleanItem {
            path: other.clone(),
            size: MIB as u64,
        }],
        &ProtectedPaths::default(),
    );
    state.update(cx, |s, cx| s.delete(plan, DeleteMode::Permanent, cx));
    wait_until(cx, &state, |s| s.deleting.is_none());
    assert!(!other.exists());
    state.read_with(cx, |s, _| {
        // `forget_duplicates` mantiene al día lo que ya lo estaba: lo borrado no estaba en
        // ningún grupo, así que los grupos siguen siendo correctos.
        assert_eq!(s.duplicates.revision, s.revision());
        assert_eq!(s.duplicates.groups.as_ref().map(|g| g.len()), Some(1));
    });
}

#[gpui_kit::test]
fn groups_from_an_older_revision_stay_outdated_after_a_deletion(cx: &mut TestAppContext) {
    let (dir, state) = (sample(), new_state(cx));
    scan_and_wait(cx, &state, dir.path());
    search_and_wait(cx, &state);
    state.update(cx, |s, _| {
        s.duplicates.revision = s.revision().wrapping_sub(1)
    });
    let target = dir.path().join("c/other.bin");
    let item = CleanItem {
        path: target,
        size: MIB as u64,
    };
    let plan = midiskscope_cleaner::preview(vec![item], &ProtectedPaths::default());
    state.update(cx, |s, cx| s.delete(plan, DeleteMode::Permanent, cx));
    wait_until(cx, &state, |s| s.deleting.is_none());
    state.read_with(cx, |s, _| assert_ne!(s.duplicates.revision, s.revision()));
}
