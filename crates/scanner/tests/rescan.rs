mod common;

use std::fs;
use std::path::Path;

use common::{run, write};
use flume::Sender;
use midiskscope_core::CancelToken;
use midiskscope_scanner::{
    rescan, NodeId, Outcome, ScanEvent, ScanOptions, ScanProgress, SharedTree,
};
use tempfile::TempDir;

struct Rescanned {
    events: Vec<ScanEvent>,
}

impl Rescanned {
    fn outcome(&self) -> &Outcome {
        match self.events.last() {
            Some(ScanEvent::Finished { outcome, .. }) => outcome,
            other => panic!("el último evento debe ser Finished, fue {other:?}"),
        }
    }

    fn progress(&self) -> &ScanProgress {
        match self.events.last() {
            Some(ScanEvent::Finished { progress, .. }) => progress,
            other => panic!("el último evento debe ser Finished, fue {other:?}"),
        }
    }
}

fn run_rescan(
    tree: &SharedTree,
    folder: NodeId,
    options: &ScanOptions,
    cancel: &CancelToken,
) -> Rescanned {
    let (sender, receiver): (Sender<ScanEvent>, _) = flume::unbounded();
    rescan(tree, folder, options, cancel, &sender);
    drop(sender);
    Rescanned {
        events: receiver.try_iter().collect(),
    }
}

fn size_of(tree: &SharedTree, path: &Path) -> u64 {
    let tree = tree.read();
    tree.node(tree.find(path).unwrap()).size
}

/// root/{a/{one 100, two 10}, b/three 1000}
fn scanned_dir() -> (TempDir, SharedTree) {
    let dir = TempDir::new().unwrap();
    write(dir.path().join("a/one"), 100);
    write(dir.path().join("a/two"), 10);
    write(dir.path().join("b/three"), 1000);
    let scanned = run(dir.path());
    (dir, scanned.tree)
}

fn id_of(tree: &SharedTree, path: &Path) -> NodeId {
    tree.read().find(path).unwrap()
}

#[test]
fn rescan_updates_only_the_rescanned_folder() {
    let (dir, tree) = scanned_dir();
    write(dir.path().join("a/new"), 500);
    fs::remove_file(dir.path().join("a/two")).unwrap();
    write(dir.path().join("b/four"), 7);
    let a = id_of(&tree, &dir.path().join("a"));

    let result = run_rescan(&tree, a, &ScanOptions::default(), &CancelToken::new());
    assert_eq!(result.outcome(), &Outcome::Completed);
    assert_eq!(size_of(&tree, &dir.path().join("a")), 600);
    // La carpeta hermana no se recorrió: conserva su valor anterior.
    assert_eq!(size_of(&tree, &dir.path().join("b")), 1000);
}

#[test]
fn rescan_recomputes_ancestor_totals() {
    let (dir, tree) = scanned_dir();
    write(dir.path().join("a/new"), 500);
    let a = id_of(&tree, &dir.path().join("a"));
    run_rescan(&tree, a, &ScanOptions::default(), &CancelToken::new());
    let tree = tree.read();
    let root = tree.node(NodeId::ROOT);
    assert_eq!((root.size, root.files), (1610, 4));
}

#[test]
fn rescan_finishes_with_whole_tree_totals_in_progress() {
    let (dir, tree) = scanned_dir();
    write(dir.path().join("a/new"), 500);
    let a = id_of(&tree, &dir.path().join("a"));
    let result = run_rescan(&tree, a, &ScanOptions::default(), &CancelToken::new());
    let progress = result.progress();
    assert_eq!((progress.files, progress.dirs, progress.size), (4, 2, 1610));
    assert!(matches!(
        result.events.last(),
        Some(ScanEvent::Finished { .. })
    ));
    let finished = result
        .events
        .iter()
        .filter(|event| matches!(event, ScanEvent::Finished { .. }))
        .count();
    assert_eq!(finished, 1);
}

#[test]
fn rescan_cancelled_before_start_leaves_the_tree_untouched() {
    let (dir, tree) = scanned_dir();
    write(dir.path().join("a/new"), 500);
    let a = id_of(&tree, &dir.path().join("a"));
    let cancel = CancelToken::new();
    cancel.cancel();
    let result = run_rescan(&tree, a, &ScanOptions::default(), &cancel);
    assert_eq!(result.outcome(), &Outcome::Cancelled);
    assert_eq!(size_of(&tree, &dir.path().join("a")), 110);
    assert_eq!(tree.read().node(NodeId::ROOT).size, 1110);
}

#[test]
fn rescan_of_a_folder_deleted_from_disk_fails_and_keeps_the_tree() {
    let (dir, tree) = scanned_dir();
    let a = id_of(&tree, &dir.path().join("a"));
    fs::remove_dir_all(dir.path().join("a")).unwrap();
    let result = run_rescan(&tree, a, &ScanOptions::default(), &CancelToken::new());
    assert!(matches!(result.outcome(), Outcome::Failed(_)));
    assert_eq!(size_of(&tree, &dir.path().join("a")), 110);
    assert_eq!(tree.read().node(NodeId::ROOT).size, 1110);
}

#[test]
fn rescan_of_a_removed_node_fails() {
    let (dir, tree) = scanned_dir();
    let a = id_of(&tree, &dir.path().join("a"));
    tree.write().remove(a);
    let result = run_rescan(&tree, a, &ScanOptions::default(), &CancelToken::new());
    assert!(matches!(result.outcome(), Outcome::Failed(_)));
    assert!(tree.read().is_removed(a));
}

#[test]
fn rescan_of_a_file_fails() {
    let (dir, tree) = scanned_dir();
    let file = id_of(&tree, &dir.path().join("a/one"));
    let result = run_rescan(&tree, file, &ScanOptions::default(), &CancelToken::new());
    assert!(matches!(result.outcome(), Outcome::Failed(_)));
    assert_eq!(size_of(&tree, &dir.path().join("a/one")), 100);
}

#[test]
fn rescan_never_reports_a_fast_ntfs_fallback() {
    let (dir, tree) = scanned_dir();
    let a = id_of(&tree, &dir.path().join("a"));
    let options = ScanOptions {
        fast_ntfs: true,
        ..ScanOptions::default()
    };
    let result = run_rescan(&tree, a, &options, &CancelToken::new());
    assert_eq!(result.outcome(), &Outcome::Completed);
    assert!(matches!(
        result.events.last(),
        Some(ScanEvent::Finished {
            fast_fallback: None,
            ..
        })
    ));
}

#[test]
fn rescan_honours_excluded_folders() {
    let (dir, tree) = scanned_dir();
    write(dir.path().join("a/skip/big"), 5000);
    write(dir.path().join("a/new"), 1);
    let a = id_of(&tree, &dir.path().join("a"));
    let options = ScanOptions {
        excluded: vec![dir.path().join("a/skip")],
        ..ScanOptions::default()
    };
    run_rescan(&tree, a, &options, &CancelToken::new());
    assert_eq!(size_of(&tree, &dir.path().join("a")), 111);
    assert!(tree.read().find(&dir.path().join("a/skip/big")).is_none());
}

#[test]
fn rescan_honours_skip_hidden() {
    let (dir, tree) = scanned_dir();
    write(dir.path().join("a/.hidden"), 5000);
    write(dir.path().join("a/visible"), 1);
    let a = id_of(&tree, &dir.path().join("a"));
    let options = ScanOptions {
        skip_hidden: true,
        ..ScanOptions::default()
    };
    run_rescan(&tree, a, &options, &CancelToken::new());
    assert_eq!(size_of(&tree, &dir.path().join("a")), 111);
    assert!(tree.read().find(&dir.path().join("a/.hidden")).is_none());
}

#[test]
fn rescan_finds_new_files_by_path() {
    let (dir, tree) = scanned_dir();
    write(dir.path().join("a/sub/deep.bin"), 42);
    let a = id_of(&tree, &dir.path().join("a"));
    run_rescan(&tree, a, &ScanOptions::default(), &CancelToken::new());
    assert_eq!(size_of(&tree, &dir.path().join("a/sub/deep.bin")), 42);
    assert_eq!(tree.read().dir_count(), 3);
}
