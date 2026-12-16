//! `ScanOptions::fast_ntfs` fuera de Windows: no hay MFT y se hace el recorrido normal.
#![cfg(not(windows))]

mod common;

use common::write;
use midiskscope_core::CancelToken;
use midiskscope_scanner::{
    scan, FastFallback, NodeId, Outcome, ScanEvent, ScanOptions, SharedTree, Tree,
};
use tempfile::TempDir;

fn scan_with(root: &std::path::Path, options: &ScanOptions) -> (SharedTree, Vec<ScanEvent>) {
    let tree = SharedTree::new(Tree::new(root));
    let (sender, receiver) = flume::unbounded();
    scan(&tree, options, &CancelToken::new(), &sender);
    drop(sender);
    (tree, receiver.try_iter().collect())
}

#[test]
fn fast_ntfs_on_a_normal_folder_gives_the_same_result_as_without_it() {
    let dir = TempDir::new().unwrap();
    write(dir.path().join("a.txt"), 100);
    write(dir.path().join("sub/b.bin"), 1000);

    let plain = ScanOptions::default();
    let fast = ScanOptions {
        fast_ntfs: true,
        ..ScanOptions::default()
    };
    let (plain_tree, _) = scan_with(dir.path(), &plain);
    let (fast_tree, events) = scan_with(dir.path(), &fast);

    assert!(matches!(
        events.last(),
        Some(ScanEvent::Finished {
            outcome: Outcome::Completed,
            ..
        })
    ));
    let (plain_tree, fast_tree) = (plain_tree.read(), fast_tree.read());
    let (a, b) = (plain_tree.node(NodeId::ROOT), fast_tree.node(NodeId::ROOT));
    assert_eq!((b.size, b.files), (1100, 2));
    assert_eq!((a.size, a.files), (b.size, b.files));
    assert!(fast_tree.find(&dir.path().join("sub/b.bin")).is_some());
}

fn fallback(events: &[ScanEvent]) -> Option<&FastFallback> {
    match events.last() {
        Some(ScanEvent::Finished { fast_fallback, .. }) => fast_fallback.as_ref(),
        other => panic!("sin Finished: {other:?}"),
    }
}

#[test]
fn the_fallback_reason_is_reported_only_when_fast_ntfs_was_asked() {
    let dir = TempDir::new().unwrap();
    write(dir.path().join("a.txt"), 1);
    let fast = ScanOptions {
        fast_ntfs: true,
        ..ScanOptions::default()
    };
    let (_, events) = scan_with(dir.path(), &fast);
    assert_eq!(fallback(&events), Some(&FastFallback::NotWholeDrive));
    let (_, events) = scan_with(dir.path(), &ScanOptions::default());
    assert_eq!(fallback(&events), None);
}

#[test]
fn fast_ntfs_still_honours_the_excluded_folders() {
    let dir = TempDir::new().unwrap();
    write(dir.path().join("keep/a"), 10);
    write(dir.path().join("skip/b"), 500);
    let options = ScanOptions {
        fast_ntfs: true,
        excluded: vec![dir.path().join("skip")],
        ..ScanOptions::default()
    };
    let (tree, _) = scan_with(dir.path(), &options);
    let tree = tree.read();
    assert_eq!(tree.node(NodeId::ROOT).size, 10);
    assert!(tree.find(&dir.path().join("skip")).is_none());
}

#[test]
fn the_fast_ntfs_option_is_off_by_default() {
    assert!(!ScanOptions::default().fast_ntfs);
}
