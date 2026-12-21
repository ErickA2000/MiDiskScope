use std::ffi::OsStr;

use tempfile::TempDir;

use super::*;
use crate::{Node, NodeKind};

const MIB: u64 = 1024 * 1024;

fn add_dir(tree: &mut Tree, parent: NodeId, name: &str) -> NodeId {
    tree.push(parent, OsStr::new(name), Node::new(NodeKind::Dir))
        .unwrap()
}

fn add_file(tree: &mut Tree, parent: NodeId, name: &str, size: u64) {
    let mut node = Node::new(NodeKind::File);
    node.size = size;
    tree.push(parent, OsStr::new(name), node).unwrap();
}

/// root/big (2 MiB, con big/inner de 2 MiB) y root/small (10 bytes).
fn sample_tree() -> Tree {
    let mut tree = Tree::new("/data");
    let big = add_dir(&mut tree, NodeId::ROOT, "big");
    let inner = add_dir(&mut tree, big, "inner");
    add_file(&mut tree, inner, "a.bin", 2 * MIB);
    let small = add_dir(&mut tree, NodeId::ROOT, "small");
    add_file(&mut tree, small, "b.txt", 10);
    tree
}

fn snapshot(root: &str, dirs: &[(&str, u64)]) -> Snapshot {
    Snapshot {
        root: root.into(),
        taken_at: 100,
        size: dirs.iter().find(|d| d.0.is_empty()).map_or(0, |d| d.1),
        files: 1,
        dirs: dirs.iter().map(|(p, s)| ((*p).to_string(), *s)).collect(),
    }
}

#[test]
fn from_tree_keeps_only_big_dirs_and_the_root() {
    let snap = Snapshot::from_tree(&sample_tree(), 42);
    assert_eq!(snap.taken_at, 42);
    assert_eq!(snap.size, 2 * MIB + 10);
    assert_eq!(snap.files, 2);
    assert_eq!(snap.size_of(""), Some(2 * MIB + 10));
    assert_eq!(snap.size_of("big"), Some(2 * MIB));
    assert_eq!(snap.size_of("big/inner"), Some(2 * MIB));
    assert_eq!(snap.size_of("small"), None);
    assert_eq!(snap.dir_count(), 3);
}

#[test]
fn from_tree_always_stores_a_tiny_root() {
    let mut tree = Tree::new("/tiny");
    add_file(&mut tree, NodeId::ROOT, "f", 5);
    let snap = Snapshot::from_tree(&tree, 1);
    assert_eq!(snap.dir_count(), 1);
    assert_eq!(snap.size_of(""), Some(5));
}

#[test]
fn relative_path_joins_names_with_slash() {
    let tree = sample_tree();
    let inner = tree.find(Path::new("/data/big/inner")).unwrap();
    assert_eq!(relative_path(&tree, inner), "big/inner");
    assert_eq!(relative_path(&tree, NodeId::ROOT), "");
}

#[test]
fn save_then_load_round_trips() {
    let dir = TempDir::new().unwrap();
    let snap = Snapshot::from_tree(&sample_tree(), 7);
    snap.save(dir.path()).unwrap();
    let loaded = Snapshot::load(dir.path(), Path::new("/data")).unwrap();
    assert_eq!(loaded, Some(snap));
}

#[test]
fn save_is_gzip_compressed() {
    let dir = TempDir::new().unwrap();
    Snapshot::from_tree(&sample_tree(), 7)
        .save(dir.path())
        .unwrap();
    let bytes = fs::read(file_for(dir.path(), Path::new("/data"))).unwrap();
    assert_eq!(&bytes[..2], &[0x1f, 0x8b]);
}

#[test]
fn save_replaces_the_previous_snapshot() {
    let dir = TempDir::new().unwrap();
    snapshot("/data", &[("", 5 * MIB)])
        .save(dir.path())
        .unwrap();
    snapshot("/data", &[("", 9 * MIB)])
        .save(dir.path())
        .unwrap();
    let loaded = Snapshot::load(dir.path(), Path::new("/data"))
        .unwrap()
        .unwrap();
    assert_eq!(loaded.size, 9 * MIB);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn load_returns_none_without_a_file() {
    let dir = TempDir::new().unwrap();
    assert_eq!(
        Snapshot::load(dir.path(), Path::new("/data")).unwrap(),
        None
    );
    let missing = dir.path().join("nope");
    assert_eq!(Snapshot::load(&missing, Path::new("/data")).unwrap(), None);
}

#[test]
fn load_returns_none_for_another_root() {
    let dir = TempDir::new().unwrap();
    snapshot("/data", &[("", MIB)]).save(dir.path()).unwrap();
    assert_eq!(
        Snapshot::load(dir.path(), Path::new("/other")).unwrap(),
        None
    );
    // Un archivo de otra carpeta puesto bajo el nombre de esta no se acepta.
    fs::copy(
        file_for(dir.path(), Path::new("/data")),
        file_for(dir.path(), Path::new("/other")),
    )
    .unwrap();
    assert_eq!(
        Snapshot::load(dir.path(), Path::new("/other")).unwrap(),
        None
    );
}

#[test]
fn load_fails_on_a_corrupt_file() {
    let dir = TempDir::new().unwrap();
    fs::write(file_for(dir.path(), Path::new("/data")), b"not gzip").unwrap();
    assert!(Snapshot::load(dir.path(), Path::new("/data")).is_err());
}

#[test]
fn clear_history_removes_the_folder_and_tolerates_absence() {
    let dir = TempDir::new().unwrap();
    let history = dir.path().join("history");
    snapshot("/data", &[("", MIB)]).save(&history).unwrap();
    clear_history(&history).unwrap();
    assert!(!history.exists());
    clear_history(&history).unwrap();
}

#[test]
fn comparison_reports_totals_and_previous_time() {
    let before = snapshot("/d", &[("", 10 * MIB)]);
    let mut after = snapshot("/d", &[("", 15 * MIB)]);
    after.taken_at = 200;
    let cmp = Comparison::new(&before, &after, 5);
    assert_eq!(
        (cmp.before, cmp.after, cmp.delta()),
        (10 * MIB, 15 * MIB, (5 * MIB) as i64)
    );
    assert_eq!(cmp.previous_at, 100);
    assert!(cmp.changes.is_empty(), "la raíz no se lista como cambio");
}

#[test]
fn comparison_ignores_changes_below_the_minimum() {
    let before = snapshot("/d", &[("", 10 * MIB), ("a", 3 * MIB), ("b", 3 * MIB)]);
    let after = snapshot(
        "/d",
        &[
            ("", 10 * MIB),
            ("a", 3 * MIB + MIB - 1),
            ("b", 3 * MIB + MIB),
        ],
    );
    let cmp = Comparison::new(&before, &after, 5);
    let paths: Vec<_> = cmp.changes.iter().map(|c| c.path.as_str()).collect();
    assert_eq!(paths, ["b"]);
}

#[test]
fn comparison_orders_by_magnitude_and_respects_limit() {
    let before = snapshot("/d", &[("", 0), ("a", 10 * MIB), ("b", 10 * MIB), ("c", 0)]);
    let after = snapshot(
        "/d",
        &[("", 0), ("a", 12 * MIB), ("b", 5 * MIB), ("c", 3 * MIB)],
    );
    let all = Comparison::new(&before, &after, 10);
    let paths: Vec<_> = all.changes.iter().map(|c| c.path.as_str()).collect();
    assert_eq!(paths, ["b", "c", "a"]);
    let limited = Comparison::new(&before, &after, 2);
    assert_eq!(limited.changes.len(), 2);
    assert_eq!(limited.changes[0].path, "b");
}

#[test]
fn comparison_detects_removed_and_new_dirs() {
    let before = snapshot("/d", &[("", 4 * MIB), ("gone", 4 * MIB)]);
    let after = snapshot("/d", &[("", 3 * MIB), ("fresh", 3 * MIB)]);
    let cmp = Comparison::new(&before, &after, 5);
    let gone = cmp.changes.iter().find(|c| c.path == "gone").unwrap();
    assert_eq!(
        (gone.before, gone.after, gone.delta()),
        (4 * MIB, 0, -(4 * MIB as i64))
    );
    let fresh = cmp.changes.iter().find(|c| c.path == "fresh").unwrap();
    assert_eq!((fresh.before, fresh.after), (0, 3 * MIB));
}

#[test]
fn comparison_replaces_ancestor_by_subfolder_that_explains_it() {
    let before = snapshot("/d", &[("", 0), ("a", 10 * MIB), ("a/b", 10 * MIB)]);
    let after = snapshot("/d", &[("", 0), ("a", 20 * MIB), ("a/b", 19 * MIB)]);
    let cmp = Comparison::new(&before, &after, 5);
    assert_eq!(cmp.changes.len(), 1);
    assert_eq!(cmp.changes[0].path, "a/b");
}

#[test]
fn comparison_keeps_ancestor_when_subfolder_explains_too_little() {
    let before = snapshot("/d", &[("", 0), ("a", 10 * MIB), ("a/b", 10 * MIB)]);
    let after = snapshot("/d", &[("", 0), ("a", 20 * MIB), ("a/b", 15 * MIB)]);
    let cmp = Comparison::new(&before, &after, 5);
    assert_eq!(cmp.changes.len(), 1);
    assert_eq!(cmp.changes[0].path, "a");
}

#[test]
fn comparison_does_not_replace_ancestor_with_opposite_sign_subfolder() {
    let before = snapshot("/d", &[("", 0), ("a", 10 * MIB), ("a/b", 20 * MIB)]);
    let after = snapshot("/d", &[("", 0), ("a", 20 * MIB), ("a/b", 10 * MIB)]);
    let cmp = Comparison::new(&before, &after, 5);
    assert_eq!(cmp.changes.len(), 1);
    assert_eq!(cmp.changes[0].path, "a");
    assert_eq!(cmp.changes[0].delta().unsigned_abs(), 10 * MIB);
}

#[test]
fn is_inside_does_not_confuse_prefix_siblings() {
    assert!(is_inside("a/b/c", "a/b"));
    assert!(is_inside("a/b", "a"));
    assert!(!is_inside("a/bc", "a/b"));
    assert!(!is_inside("a/b", "a/b"));
    assert!(!is_inside("a", "a/b"));
}

#[test]
fn comparison_keeps_prefix_siblings_separate() {
    let before = snapshot("/d", &[("", 0), ("a/b", 0), ("a/bc", 0)]);
    let after = snapshot("/d", &[("", 0), ("a/b", 3 * MIB), ("a/bc", 2 * MIB)]);
    let cmp = Comparison::new(&before, &after, 5);
    assert_eq!(cmp.changes.len(), 2);
}

#[test]
fn scanning_a_real_folder_produces_a_snapshot() {
    let tmp = TempDir::new().unwrap();
    fs::create_dir(tmp.path().join("big")).unwrap();
    fs::write(tmp.path().join("big/f.bin"), vec![1u8; 2 * MIB as usize]).unwrap();
    let tree = {
        let shared = crate::SharedTree::new(Tree::new(tmp.path()));
        let (tx, _rx) = flume::unbounded();
        crate::scan(
            &shared,
            &crate::ScanOptions::default(),
            &midiskscope_core::CancelToken::new(),
            &tx,
        );
        let guard = shared.read();
        Snapshot::from_tree(&guard, 1)
    };
    let snap = tree;
    assert_eq!(snap.size_of("big"), Some(2 * MIB));
}
