mod common;

use common::{run, run_options, run_with, write};
use midiskscope_core::{CancelToken, Category};
use midiskscope_scanner::{NodeId, Outcome, ScanEvent, ScanOptions};
use tempfile::TempDir;

#[test]
fn aggregates_sizes_and_counts_of_nested_folders() {
    let dir = TempDir::new().unwrap();
    write(dir.path().join("a.txt"), 100);
    write(dir.path().join("sub/b.mp4"), 1000);
    write(dir.path().join("sub/deep/c.zip"), 10);
    let scanned = run(dir.path());

    assert_eq!(scanned.outcome(), &Outcome::Completed);
    let tree = scanned.tree.read();
    let root = tree.node(NodeId::ROOT);
    assert_eq!((root.size, root.files), (1110, 3));
    assert_eq!(tree.dir_count(), 2);
    let sub = tree.find(&dir.path().join("sub")).unwrap();
    assert_eq!((tree.node(sub).size, tree.node(sub).files), (1010, 2));
    // La categoría concreta depende de dónde viva el TempDir (/tmp se trata como caché).
    let by_category: (u64, u64) = Category::ALL
        .iter()
        .map(|category| tree.category(*category))
        .fold((0, 0), |(size, files), total| {
            (size + total.size, files + total.files)
        });
    assert_eq!(by_category, (1110, 3));
    let (_, progress) = scanned.finished();
    assert_eq!((progress.files, progress.dirs, progress.size), (3, 2, 1110));
    assert_eq!(progress.issues, 0);
}

#[test]
fn empty_folder_completes_with_zero_totals() {
    let dir = TempDir::new().unwrap();
    let scanned = run(dir.path());
    assert_eq!(scanned.outcome(), &Outcome::Completed);
    let tree = scanned.tree.read();
    let root = tree.node(NodeId::ROOT);
    assert_eq!((root.size, root.files), (0, 0));
    assert_eq!(tree.children(NodeId::ROOT).count(), 0);
    assert_eq!(tree.issue_count(), 0);
}

#[test]
fn finished_is_the_single_and_last_event() {
    let dir = TempDir::new().unwrap();
    write(dir.path().join("a"), 1);
    let scanned = run(dir.path());
    let finished = scanned
        .events
        .iter()
        .filter(|event| matches!(event, ScanEvent::Finished { .. }))
        .count();
    assert_eq!(finished, 1);
    assert!(matches!(
        scanned.events.last(),
        Some(ScanEvent::Finished { .. })
    ));
}

#[test]
fn finished_event_carries_insights_of_the_scan() {
    let dir = TempDir::new().unwrap();
    write(dir.path().join("big.bin"), 500);
    write(dir.path().join("small.bin"), 5);
    let scanned = run(dir.path());
    let Some(ScanEvent::Finished { insights, .. }) = scanned.events.last() else {
        panic!("sin Finished");
    };
    let tree = scanned.tree.read();
    let names: Vec<_> = insights
        .largest
        .iter()
        .map(|id| tree.display_name(*id))
        .collect();
    assert_eq!(names, ["big.bin", "small.bin"]);
}

#[test]
fn cancelling_before_the_scan_yields_cancelled() {
    let dir = TempDir::new().unwrap();
    write(dir.path().join("a/b.txt"), 10);
    let cancel = CancelToken::new();
    cancel.cancel();
    let scanned = run_with(dir.path(), &cancel);
    assert_eq!(scanned.outcome(), &Outcome::Cancelled);
    assert!(matches!(
        scanned.events.last(),
        Some(ScanEvent::Finished { .. })
    ));
}

#[test]
fn missing_root_fails_with_a_message() {
    let dir = TempDir::new().unwrap();
    let scanned = run(&dir.path().join("no-existe"));
    match scanned.outcome() {
        Outcome::Failed(message) => assert!(!message.is_empty()),
        other => panic!("se esperaba Failed, fue {other:?}"),
    }
    assert_eq!(scanned.tree.read().node(NodeId::ROOT).size, 0);
}

#[test]
fn file_as_root_does_not_report_completed_with_content() {
    let dir = TempDir::new().unwrap();
    write(dir.path().join("f.txt"), 10);
    let scanned = run(&dir.path().join("f.txt"));
    // Un archivo no tiene hijos: nunca debe aparecer contenido en el árbol.
    assert_eq!(scanned.tree.read().children(NodeId::ROOT).count(), 0);
}

#[test]
fn names_with_newlines_and_spaces_are_kept_verbatim() {
    let dir = TempDir::new().unwrap();
    write(dir.path().join("line\nbreak.txt"), 7);
    write(dir.path().join("  spaced  name "), 3);
    let scanned = run(dir.path());
    let tree = scanned.tree.read();
    let id = tree.find(&dir.path().join("line\nbreak.txt")).unwrap();
    assert_eq!(tree.display_name(id), "line\nbreak.txt");
    assert!(tree.find(&dir.path().join("  spaced  name ")).is_some());
    assert_eq!(tree.node(NodeId::ROOT).size, 10);
}

#[test]
fn scan_options_exclude_listed_folders() {
    use midiskscope_scanner::{scan, ScanOptions, SharedTree, Tree};
    let dir = TempDir::new().unwrap();
    write(dir.path().join("keep/a"), 10);
    write(dir.path().join("skip/b"), 1000);
    let tree = SharedTree::new(Tree::new(dir.path()));
    let (sender, _receiver) = flume::unbounded();
    let options = ScanOptions {
        excluded: vec![dir.path().join("skip")],
        ..ScanOptions::default()
    };
    scan(&tree, &options, &CancelToken::new(), &sender);
    let tree = tree.read();
    assert_eq!(tree.node(NodeId::ROOT).size, 10);
    assert!(tree.find(&dir.path().join("skip")).is_none());
}

#[cfg(unix)]
mod unix {
    use std::ffi::OsStr;
    use std::fs;
    use std::os::unix::ffi::OsStrExt as _;
    use std::os::unix::fs::{symlink, PermissionsExt as _};

    use midiskscope_scanner::NodeKind;

    use super::*;

    #[test]
    fn symlink_to_a_folder_is_not_followed() {
        let outside = TempDir::new().unwrap();
        write(outside.path().join("huge.bin"), 50_000);
        let dir = TempDir::new().unwrap();
        write(dir.path().join("real.txt"), 10);
        symlink(outside.path(), dir.path().join("link")).unwrap();
        let scanned = run(dir.path());

        assert_eq!(scanned.outcome(), &Outcome::Completed);
        let tree = scanned.tree.read();
        assert!(tree.node(NodeId::ROOT).size < 50_000);
        let link = tree.find(&dir.path().join("link")).unwrap();
        assert_eq!(tree.node(link).kind, NodeKind::Special);
        assert_eq!(tree.children(link).count(), 0);
        assert!(tree.find(&dir.path().join("link/huge.bin")).is_none());
        assert_eq!(tree.node(NodeId::ROOT).files, 1);
    }

    #[test]
    fn symlink_to_a_file_does_not_count_the_target_twice() {
        let dir = TempDir::new().unwrap();
        write(dir.path().join("data.bin"), 40_000);
        symlink(dir.path().join("data.bin"), dir.path().join("alias")).unwrap();
        let scanned = run(dir.path());
        let tree = scanned.tree.read();
        let alias = tree.find(&dir.path().join("alias")).unwrap();
        assert_eq!(tree.node(alias).kind, NodeKind::Special);
        assert!(tree.node(alias).size < 40_000);
        assert_eq!(tree.node(NodeId::ROOT).files, 1);
    }

    #[test]
    fn symlink_cycle_terminates() {
        let dir = TempDir::new().unwrap();
        write(dir.path().join("sub/file"), 5);
        symlink(dir.path(), dir.path().join("sub/loop")).unwrap();
        let scanned = run(dir.path());
        assert_eq!(scanned.outcome(), &Outcome::Completed);
        let tree = scanned.tree.read();
        assert_eq!(tree.node(NodeId::ROOT).files, 1);
        assert_eq!(tree.dir_count(), 1);
    }

    #[test]
    fn broken_symlink_is_listed_without_issues() {
        let dir = TempDir::new().unwrap();
        symlink(dir.path().join("missing"), dir.path().join("dangling")).unwrap();
        let scanned = run(dir.path());
        assert_eq!(scanned.outcome(), &Outcome::Completed);
        let tree = scanned.tree.read();
        let id = tree.find(&dir.path().join("dangling")).unwrap();
        assert_eq!(tree.node(id).kind, NodeKind::Special);
        assert_eq!(tree.issue_count(), 0);
    }

    #[test]
    fn hard_links_are_counted_once() {
        let dir = TempDir::new().unwrap();
        write(dir.path().join("a.bin"), 3000);
        fs::hard_link(dir.path().join("a.bin"), dir.path().join("b.bin")).unwrap();
        fs::hard_link(dir.path().join("a.bin"), dir.path().join("c.bin")).unwrap();
        let scanned = run(dir.path());
        let tree = scanned.tree.read();
        assert_eq!(tree.node(NodeId::ROOT).size, 3000);
        assert!(tree.node(NodeId::ROOT).disk < 3 * 4096);
    }

    #[test]
    fn independent_files_of_equal_size_are_all_counted() {
        let dir = TempDir::new().unwrap();
        write(dir.path().join("a.bin"), 3000);
        write(dir.path().join("b.bin"), 3000);
        let scanned = run(dir.path());
        assert_eq!(scanned.tree.read().node(NodeId::ROOT).size, 6000);
    }

    /// Restaura los permisos aunque el test falle, para que `TempDir` pueda borrar.
    struct Restore(std::path::PathBuf);
    impl Drop for Restore {
        fn drop(&mut self) {
            let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
        }
    }

    #[test]
    fn unreadable_folder_becomes_an_issue_and_the_scan_continues() {
        let dir = TempDir::new().unwrap();
        write(dir.path().join("ok/a.txt"), 10);
        write(dir.path().join("locked/secret.txt"), 999);
        let locked = dir.path().join("locked");
        let _restore = Restore(locked.clone());
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        if fs::read_dir(&locked).is_ok() {
            return; // root u otro usuario con CAP_DAC_OVERRIDE: el permiso no se aplica
        }
        let scanned = run(dir.path());

        assert_eq!(scanned.outcome(), &Outcome::Completed);
        let tree = scanned.tree.read();
        assert!(tree.issue_count() >= 1);
        assert!(tree.issues().iter().any(|issue| issue.path == locked));
        assert_eq!(tree.node(NodeId::ROOT).size, 10);
        let (_, progress) = scanned.finished();
        assert_eq!(progress.issues, tree.issue_count());
    }

    #[test]
    fn non_utf8_names_are_kept_and_displayed_lossily() {
        let dir = TempDir::new().unwrap();
        let name = OsStr::from_bytes(b"caf\xe9.txt");
        write(dir.path().join(name), 12);
        let scanned = run(dir.path());
        assert_eq!(scanned.outcome(), &Outcome::Completed);
        let tree = scanned.tree.read();
        let id = tree.find(&dir.path().join(name)).unwrap();
        assert_eq!(tree.name(id).as_bytes(), b"caf\xe9.txt");
        assert_eq!(tree.display_name(id), "caf\u{fffd}.txt");
        assert_eq!(tree.path(id), dir.path().join(name));
        assert_eq!(tree.node(id).size, 12);
    }
}

fn hidden_layout(root: &std::path::Path) {
    write(root.join("visible.txt"), 10);
    write(root.join(".hidden.txt"), 100);
    write(root.join(".cache/inner.bin"), 1000);
    write(root.join("sub/.secret"), 10_000);
    write(root.join("sub/ok.txt"), 1);
}

#[test]
fn skip_hidden_leaves_out_dot_files_and_folders_with_their_sizes() {
    let dir = TempDir::new().unwrap();
    hidden_layout(dir.path());
    let options = ScanOptions {
        skip_hidden: true,
        ..ScanOptions::default()
    };
    let scanned = run_options(dir.path(), &options);

    assert_eq!(scanned.outcome(), &Outcome::Completed);
    let tree = scanned.tree.read();
    assert!(tree.find(&dir.path().join(".hidden.txt")).is_none());
    assert!(tree.find(&dir.path().join(".cache")).is_none());
    assert!(tree.find(&dir.path().join(".cache/inner.bin")).is_none());
    assert!(tree.find(&dir.path().join("sub/.secret")).is_none());
    assert!(tree.find(&dir.path().join("sub/ok.txt")).is_some());
    let root = tree.node(NodeId::ROOT);
    assert_eq!((root.size, root.files), (11, 2));
}

#[test]
fn hidden_entries_are_scanned_by_default() {
    let dir = TempDir::new().unwrap();
    hidden_layout(dir.path());
    let scanned = run(dir.path());
    let tree = scanned.tree.read();
    assert!(tree.find(&dir.path().join(".cache/inner.bin")).is_some());
    let root = tree.node(NodeId::ROOT);
    assert_eq!((root.size, root.files), (11_111, 5));
}

#[test]
fn skip_hidden_still_scans_a_hidden_root() {
    let parent = TempDir::new().unwrap();
    let root = parent.path().join(".hidden-root");
    write(root.join("a.txt"), 7);
    write(root.join(".b"), 3);
    let options = ScanOptions {
        skip_hidden: true,
        ..ScanOptions::default()
    };
    let scanned = run_options(&root, &options);
    let tree = scanned.tree.read();
    let node = tree.node(NodeId::ROOT);
    assert_eq!((node.size, node.files), (7, 1));
}
