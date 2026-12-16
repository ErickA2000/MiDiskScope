//! Evolución del total de una carpeta (E8): `record_point` y `Scan.timeline`, siempre con una
//! carpeta de historial temporal.

use midiskscope_scanner::Timeline;

use super::*;

/// Instantánea del escaneo actual de `state`, con la fecha dada.
fn snapshot_at(cx: &mut TestAppContext, state: &Entity<AppState>, taken_at: i64) -> Snapshot {
    state.read_with(cx, |s, _| {
        Snapshot::from_tree(&s.scan.as_ref().unwrap().tree.read(), taken_at)
    })
}

fn timeline_of(cx: &mut TestAppContext, state: &Entity<AppState>) -> Vec<HistoryPoint> {
    state.read_with(cx, |s, _| {
        s.scan.as_ref().unwrap().timeline.as_ref().clone()
    })
}

fn timeline_file(history: &Path) -> std::path::PathBuf {
    fs::read_dir(history)
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.to_string_lossy().ends_with(".timeline.json"))
        .expect("no hay archivo de evolución")
}

/// Estado sin carpeta de historial propia: `record_point` se prueba aparte, sin que el
/// guardado automático del escaneo escriba en la misma carpeta.
fn bare_state(cx: &mut TestAppContext) -> Entity<AppState> {
    cx.executor().allow_parking();
    cx.new(AppState::new)
}

/// Deja en `history` una evolución de `root` con un punto antiguo, para no depender de la hora.
fn seed(history: &Path, root: &Path, size: u64) {
    let mut timeline = Timeline::new(root);
    timeline.push(HistoryPoint {
        taken_at: 1_000,
        size,
        files: 1,
    });
    timeline.save(history).unwrap();
}

fn sizes(points: &[HistoryPoint]) -> Vec<u64> {
    points.iter().map(|p| p.size).collect()
}

#[gpui_kit::test]
fn the_first_point_is_just_the_current_scan(cx: &mut TestAppContext) {
    let (dir, history) = (sample(), TempDir::new().unwrap());
    let state = bare_state(cx);
    scan_and_wait(cx, &state, dir.path());
    let current = snapshot_at(cx, &state, 1_000);
    let points = record_point(history.path(), dir.path(), None, &current);
    assert_eq!(points.len(), 1);
    assert_eq!((points[0].taken_at, points[0].size), (1_000, current.size));
    assert_eq!(points[0].files, current.files);
}

#[gpui_kit::test]
fn an_old_history_seeds_the_evolution_with_the_previous_scan(cx: &mut TestAppContext) {
    let (dir, history) = (sample(), TempDir::new().unwrap());
    let state = bare_state(cx);
    scan_and_wait(cx, &state, dir.path());
    let previous = snapshot_at(cx, &state, 1_000);
    write(dir.path().join("big/a.bin"), MIB * 9 / 2);
    scan_and_wait(cx, &state, dir.path());
    let current = snapshot_at(cx, &state, 2_000);
    let points = record_point(history.path(), dir.path(), Some(&previous), &current);
    assert_eq!(
        sizes(&points),
        [(MIB * 3) as u64, (MIB * 6) as u64],
        "primero el anterior"
    );
    assert_eq!(points[0].taken_at, 1_000);
    assert_eq!(points[1].taken_at, 2_000);
}

#[gpui_kit::test]
fn an_existing_evolution_is_extended_without_reseeding(cx: &mut TestAppContext) {
    let (dir, history) = (sample(), TempDir::new().unwrap());
    let state = bare_state(cx);
    scan_and_wait(cx, &state, dir.path());
    let first = snapshot_at(cx, &state, 1_000);
    record_point(history.path(), dir.path(), None, &first);
    let second = snapshot_at(cx, &state, 2_000);
    let points = record_point(history.path(), dir.path(), Some(&first), &second);
    assert_eq!(points.len(), 2, "el anterior no se añade dos veces");
    let third = snapshot_at(cx, &state, 3_000);
    let points = record_point(history.path(), dir.path(), Some(&second), &third);
    let dates: Vec<_> = points.iter().map(|p| p.taken_at).collect();
    assert_eq!(dates, [1_000, 2_000, 3_000]);
    // Y queda guardada: se lee igual desde el disco.
    let saved = Timeline::load(history.path(), dir.path()).unwrap();
    assert_eq!(saved.points, points);
}

#[gpui_kit::test]
fn a_corrupt_evolution_file_starts_again_instead_of_failing(cx: &mut TestAppContext) {
    let (dir, history) = (sample(), TempDir::new().unwrap());
    let state = bare_state(cx);
    scan_and_wait(cx, &state, dir.path());
    let first = snapshot_at(cx, &state, 1_000);
    record_point(history.path(), dir.path(), None, &first);
    fs::write(timeline_file(history.path()), b"{ no es json").unwrap();
    let second = snapshot_at(cx, &state, 2_000);
    let points = record_point(history.path(), dir.path(), None, &second);
    assert_eq!(points.len(), 1);
    assert_eq!(points[0].taken_at, 2_000);
}

#[gpui_kit::test]
fn the_evolution_never_exceeds_its_maximum(cx: &mut TestAppContext) {
    let (dir, history) = (sample(), TempDir::new().unwrap());
    let state = bare_state(cx);
    scan_and_wait(cx, &state, dir.path());
    let mut points = Vec::new();
    for at in 0..(Timeline::MAX_POINTS as i64 + 5) {
        let current = snapshot_at(cx, &state, 1_000 + at);
        points = record_point(history.path(), dir.path(), None, &current);
    }
    assert_eq!(points.len(), Timeline::MAX_POINTS);
    assert_eq!(points[0].taken_at, 1_005, "se olvidan los más antiguos");
}

#[gpui_kit::test]
fn the_first_scan_has_a_single_point_in_its_timeline(cx: &mut TestAppContext) {
    let (dir, history) = (sample(), TempDir::new().unwrap());
    let state = new_state(cx, history.path());
    scan_and_wait(cx, &state, dir.path());
    wait_until(cx, &state, |s| {
        s.scan.as_ref().is_some_and(|s| !s.timeline.is_empty())
    });
    assert_eq!(sizes(&timeline_of(cx, &state)), [(MIB * 3) as u64]);
}

#[gpui_kit::test]
fn a_full_scan_adds_a_point_after_the_saved_ones(cx: &mut TestAppContext) {
    let (dir, history) = (sample(), TempDir::new().unwrap());
    seed(history.path(), dir.path(), 7);
    let state = new_state(cx, history.path());
    scan_and_wait(cx, &state, dir.path());
    wait_until(cx, &state, |s| {
        s.scan.as_ref().is_some_and(|s| !s.timeline.is_empty())
    });
    assert_eq!(sizes(&timeline_of(cx, &state)), [7, (MIB * 3) as u64]);
}

#[gpui_kit::test]
fn a_scan_of_another_folder_has_its_own_timeline(cx: &mut TestAppContext) {
    let (dir, other, history) = (sample(), sample(), TempDir::new().unwrap());
    seed(history.path(), dir.path(), 7);
    let state = new_state(cx, history.path());
    scan_and_wait(cx, &state, other.path());
    wait_until(cx, &state, |s| {
        s.scan.as_ref().is_some_and(|s| !s.timeline.is_empty())
    });
    assert_eq!(
        timeline_of(cx, &state).len(),
        1,
        "no hereda el de otra carpeta"
    );
}

#[gpui_kit::test]
fn without_a_history_dir_the_timeline_stays_empty(cx: &mut TestAppContext) {
    let dir = sample();
    cx.executor().allow_parking();
    let state = cx.new(AppState::new);
    scan_and_wait(cx, &state, dir.path());
    settle(cx);
    assert!(timeline_of(cx, &state).is_empty());
}

#[gpui_kit::test]
fn disabling_history_empties_the_timeline_and_deletes_the_file(cx: &mut TestAppContext) {
    let (dir, scratch) = (sample(), TempDir::new().unwrap());
    let history = scratch.path().join("history");
    seed(&history, dir.path(), 7);
    let state = new_state(cx, &history);
    scan_and_wait(cx, &state, dir.path());
    wait_until(cx, &state, |s| {
        s.scan.as_ref().is_some_and(|s| s.timeline.len() == 2)
    });
    state.update(cx, |state, cx| state.set_keep_history(false, cx));
    assert!(timeline_of(cx, &state).is_empty());
    wait_until(cx, &state, |_| !history.exists());
}

#[gpui_kit::test]
fn keep_history_off_records_no_points(cx: &mut TestAppContext) {
    let (dir, history) = (sample(), TempDir::new().unwrap());
    let state = new_state(cx, history.path());
    state.update(cx, |state, cx| state.set_keep_history(false, cx));
    scan_and_wait(cx, &state, dir.path());
    settle(cx);
    assert!(timeline_of(cx, &state).is_empty());
    assert!(fs::read_dir(history.path()).map_or(true, |mut entries| entries.next().is_none()));
}
