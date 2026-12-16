//! Evolución de una carpeta (E8): `Timeline`.

use std::fs;
use std::path::Path;

use midiskscope_scanner::{HistoryPoint, Timeline};
use tempfile::TempDir;

fn point(taken_at: i64, size: u64) -> HistoryPoint {
    HistoryPoint {
        taken_at,
        size,
        files: size / 10,
    }
}

#[test]
fn push_keeps_points_sorted_by_date() {
    let mut timeline = Timeline::new(Path::new("/data"));
    for at in [30, 10, 20] {
        timeline.push(point(at, at as u64));
    }
    let dates: Vec<_> = timeline.points.iter().map(|p| p.taken_at).collect();
    assert_eq!(dates, vec![10, 20, 30]);
}

#[test]
fn push_replaces_a_point_with_the_same_date() {
    let mut timeline = Timeline::new(Path::new("/data"));
    timeline.push(point(10, 1));
    timeline.push(point(20, 2));
    timeline.push(point(10, 99));
    assert_eq!(timeline.points, vec![point(10, 99), point(20, 2)]);
}

#[test]
fn push_forgets_the_oldest_points_beyond_the_limit() {
    let mut timeline = Timeline::new(Path::new("/data"));
    let extra = 5;
    for at in 0..(Timeline::MAX_POINTS + extra) as i64 {
        timeline.push(point(at, 1));
    }
    assert_eq!(timeline.points.len(), Timeline::MAX_POINTS);
    assert_eq!(timeline.points[0].taken_at, extra as i64);
    // Un punto antiguo que llega tarde no desplaza a los recientes.
    timeline.push(point(-1, 1));
    assert_eq!(timeline.points.len(), Timeline::MAX_POINTS);
    assert_eq!(timeline.points[0].taken_at, extra as i64);
}

#[test]
fn save_and_load_round_trip() {
    let dir = TempDir::new().unwrap();
    let root = Path::new("/data/projects");
    let mut timeline = Timeline::new(root);
    timeline.push(point(10, 100));
    timeline.push(point(20, 200));
    timeline.save(dir.path()).unwrap();
    let loaded = Timeline::load(dir.path(), root).unwrap();
    assert_eq!(loaded, timeline);
}

#[test]
fn saving_again_replaces_the_previous_file() {
    let dir = TempDir::new().unwrap();
    let root = Path::new("/data");
    let mut timeline = Timeline::new(root);
    timeline.push(point(1, 1));
    timeline.save(dir.path()).unwrap();
    timeline.push(point(2, 2));
    timeline.save(dir.path()).unwrap();
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    assert_eq!(Timeline::load(dir.path(), root).unwrap().points.len(), 2);
}

#[test]
fn loading_a_missing_file_gives_an_empty_timeline() {
    let dir = TempDir::new().unwrap();
    let root = Path::new("/data");
    let loaded = Timeline::load(dir.path(), root).unwrap();
    assert!(loaded.points.is_empty());
    assert_eq!(loaded.root, "/data");
}

#[test]
fn another_root_has_its_own_empty_timeline() {
    let dir = TempDir::new().unwrap();
    let mut timeline = Timeline::new(Path::new("/a"));
    timeline.push(point(1, 1));
    timeline.save(dir.path()).unwrap();
    assert!(Timeline::load(dir.path(), Path::new("/b"))
        .unwrap()
        .points
        .is_empty());
}

#[test]
fn a_file_of_another_version_is_ignored() {
    let dir = TempDir::new().unwrap();
    let root = Path::new("/a");
    let mut timeline = Timeline::new(root);
    timeline.push(point(1, 1));
    timeline.save(dir.path()).unwrap();
    let file = fs::read_dir(dir.path())
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains("\"version\":1"));
    fs::write(&file, text.replace("\"version\":1", "\"version\":99")).unwrap();
    assert!(Timeline::load(dir.path(), root).unwrap().points.is_empty());
}

#[test]
fn a_corrupt_file_is_an_error() {
    let dir = TempDir::new().unwrap();
    let root = Path::new("/a");
    Timeline::new(root).save(dir.path()).unwrap();
    let file = fs::read_dir(dir.path())
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    fs::write(file, "not json").unwrap();
    assert!(Timeline::load(dir.path(), root).is_err());
}
