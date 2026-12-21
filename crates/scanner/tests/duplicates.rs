//! Búsqueda de duplicados (E1) con archivos reales en un directorio temporal.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use common::run;
use midiskscope_core::CancelToken;
use midiskscope_scanner::{
    candidates, find_duplicates, Candidates, DuplicateFile, DuplicateGroup, DuplicateProgress,
};
use tempfile::TempDir;

fn put(dir: &Path, name: &str, content: &[u8]) -> PathBuf {
    let path = dir.join(name);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(&path, content).unwrap();
    path
}

fn groups_of(dir: &Path, min_size: u64) -> Vec<DuplicateGroup> {
    let scanned = run(dir);
    let found = candidates(&scanned.tree.read(), min_size);
    find_duplicates(found, &CancelToken::new(), &mut |_| {}).unwrap()
}

fn names(group: &DuplicateGroup, root: &Path) -> Vec<String> {
    group
        .files
        .iter()
        .map(|f| {
            f.path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

#[test]
fn candidates_group_by_size_and_skip_singles_empties_and_small_files() {
    let dir = TempDir::new().unwrap();
    put(dir.path(), "a.bin", &[1; 100]);
    put(dir.path(), "b.bin", &[2; 100]);
    put(dir.path(), "single.bin", &[3; 150]);
    put(dir.path(), "e1.bin", b"");
    put(dir.path(), "e2.bin", b"");
    put(dir.path(), "s1.bin", &[4; 10]);
    put(dir.path(), "s2.bin", &[5; 10]);
    // Dos carpetas no son candidatas aunque tengan el mismo tamaño.
    fs::create_dir(dir.path().join("d1")).unwrap();
    fs::create_dir(dir.path().join("d2")).unwrap();

    let scanned = run(dir.path());
    let tree = scanned.tree.read();
    let all = candidates(&tree, 1);
    let sizes: Vec<_> = all.iter().map(|c| (c.size, c.files.len())).collect();
    assert_eq!(sizes, vec![(100, 2), (10, 2)]);

    let big = candidates(&tree, 50);
    assert_eq!(big.len(), 1);
    assert_eq!(big[0].size, 100);
    assert!(candidates(&tree, 1000).is_empty());
}

#[test]
fn identical_files_make_one_group_sorted_by_path() {
    let dir = TempDir::new().unwrap();
    put(dir.path(), "z/copy.txt", b"same content here");
    put(dir.path(), "a/copy.txt", b"same content here");
    put(dir.path(), "m.txt", b"same content here");

    let groups = groups_of(dir.path(), 1);
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].size, 17);
    assert_eq!(
        names(&groups[0], dir.path()),
        vec!["a/copy.txt", "m.txt", "z/copy.txt"]
    );
    assert_eq!(groups[0].reclaimable(), 34);
}

#[test]
fn same_size_but_different_content_is_not_a_duplicate() {
    let dir = TempDir::new().unwrap();
    put(dir.path(), "a.txt", b"aaaaaaaa");
    put(dir.path(), "b.txt", b"bbbbbbbb");
    assert!(groups_of(dir.path(), 1).is_empty());
}

#[test]
fn large_files_with_the_same_start_but_different_end_are_not_duplicates() {
    let dir = TempDir::new().unwrap();
    let mut a = vec![7u8; 200 * 1024];
    let b = a.clone();
    *a.last_mut().unwrap() = 8;
    put(dir.path(), "a.bin", &a);
    put(dir.path(), "b.bin", &b);
    assert!(groups_of(dir.path(), 1).is_empty());
}

#[test]
fn large_identical_files_are_confirmed_with_the_full_hash() {
    let dir = TempDir::new().unwrap();
    let data = vec![9u8; 200 * 1024];
    put(dir.path(), "a.bin", &data);
    put(dir.path(), "b.bin", &data);
    let groups = groups_of(dir.path(), 1);
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].reclaimable(), 200 * 1024);
}

#[cfg(unix)]
#[test]
fn hard_links_are_not_duplicates_of_each_other() {
    let dir = TempDir::new().unwrap();
    let a = put(dir.path(), "a.bin", &[1; 64]);
    let b = dir.path().join("b.bin");
    fs::hard_link(&a, &b).unwrap();
    let modified = fs::metadata(&a).unwrap().modified().unwrap();
    let secs = modified
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let file = |path| DuplicateFile {
        path,
        modified: secs,
    };
    let found = vec![Candidates {
        size: 64,
        files: vec![file(a.clone()), file(b)],
    }];
    let groups = find_duplicates(found, &CancelToken::new(), &mut |_| {}).unwrap();
    assert!(groups.is_empty());
}

#[cfg(unix)]
#[test]
fn a_hard_link_and_a_real_copy_leave_one_group_of_two() {
    let dir = TempDir::new().unwrap();
    let a = put(dir.path(), "a.bin", &[1; 64]);
    fs::hard_link(&a, dir.path().join("b.bin")).unwrap();
    put(dir.path(), "c.bin", &[1; 64]);
    let groups = groups_of(dir.path(), 1);
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].files.len(), 2);
}

#[test]
fn a_file_deleted_after_candidates_is_dropped() {
    let dir = TempDir::new().unwrap();
    put(dir.path(), "a.txt", b"hello");
    let gone = put(dir.path(), "b.txt", b"hello");
    let scanned = run(dir.path());
    let found = candidates(&scanned.tree.read(), 1);
    fs::remove_file(gone).unwrap();
    let groups = find_duplicates(found, &CancelToken::new(), &mut |_| {}).unwrap();
    assert!(groups.is_empty());
}

#[test]
fn a_file_whose_size_changed_after_candidates_is_dropped() {
    let dir = TempDir::new().unwrap();
    put(dir.path(), "a.txt", b"hello");
    let changed = put(dir.path(), "b.txt", b"hello");
    let scanned = run(dir.path());
    let found = candidates(&scanned.tree.read(), 1);
    fs::write(changed, b"hello world").unwrap();
    let groups = find_duplicates(found, &CancelToken::new(), &mut |_| {}).unwrap();
    assert!(groups.is_empty());
}

#[test]
fn group_dates_come_from_the_disk_not_from_the_scan() {
    let dir = TempDir::new().unwrap();
    let data = vec![3u8; 100 * 1024];
    put(dir.path(), "a.bin", &data);
    let touched = put(dir.path(), "b.bin", &data);
    let scanned = run(dir.path());
    let mut found = candidates(&scanned.tree.read(), 1);
    // La fecha guardada del escaneo ya no coincide con la del disco.
    for file in &mut found[0].files {
        if file.path == touched {
            file.modified -= 1000;
        }
    }
    // La fecha del escaneo es otra, pero el grupo lleva la que se leyó del disco.
    let groups = find_duplicates(found, &CancelToken::new(), &mut |_| {}).unwrap();
    assert_eq!(groups.len(), 1);
    let modified = fs::metadata(&touched).unwrap().modified().unwrap();
    let secs = modified
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    assert!(groups[0].files.iter().all(|f| f.modified == secs));
}

#[test]
fn cancelling_returns_none() {
    let dir = TempDir::new().unwrap();
    put(dir.path(), "a.txt", b"hello");
    put(dir.path(), "b.txt", b"hello");
    let scanned = run(dir.path());
    let found = candidates(&scanned.tree.read(), 1);
    let cancel = CancelToken::new();
    cancel.cancel();
    assert!(find_duplicates(found, &cancel, &mut |_| {}).is_none());
}

#[test]
fn groups_are_ordered_by_reclaimable_space_then_path() {
    let dir = TempDir::new().unwrap();
    // Recuperable: 3 copias de 10 B = 20; 2 de 50 B = 50; 2 de 20 B = 20 (dos grupos).
    for n in 0..3 {
        put(dir.path(), &format!("small{n}.txt"), b"0123456789");
    }
    put(dir.path(), "big1.txt", &[b'b'; 50]);
    put(dir.path(), "big2.txt", &[b'b'; 50]);
    put(dir.path(), "x1.txt", &[b'c'; 20]);
    put(dir.path(), "x2.txt", &[b'c'; 20]);
    put(dir.path(), "a1.txt", &[b'd'; 20]);
    put(dir.path(), "a2.txt", &[b'd'; 20]);

    let groups = groups_of(dir.path(), 1);
    let reclaim: Vec<_> = groups.iter().map(|g| g.reclaimable()).collect();
    assert_eq!(reclaim, vec![50, 20, 20, 20]);
    // A igual recuperable, por la primera ruta.
    let first: Vec<_> = groups
        .iter()
        .map(|g| {
            g.files[0]
                .path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(first, vec!["big1.txt", "a1.txt", "small0.txt", "x1.txt"]);
}

#[test]
fn progress_reports_files_read_out_of_the_total() {
    let dir = TempDir::new().unwrap();
    put(dir.path(), "a1.txt", b"aaaa");
    put(dir.path(), "a2.txt", b"aaaa");
    put(dir.path(), "b1.txt", b"bbbbbb");
    put(dir.path(), "b2.txt", b"bbbbbb");
    put(dir.path(), "b3.txt", b"bbbbbb");
    let scanned = run(dir.path());
    let found = candidates(&scanned.tree.read(), 1);
    let mut seen = Vec::new();
    find_duplicates(found, &CancelToken::new(), &mut |p| seen.push(p)).unwrap();
    assert_eq!(
        seen,
        vec![
            DuplicateProgress { done: 3, total: 5 },
            DuplicateProgress { done: 5, total: 5 },
        ]
    );
}

#[test]
fn no_candidates_gives_no_groups_and_no_progress() {
    let mut calls = 0;
    let groups = find_duplicates(Vec::new(), &CancelToken::new(), &mut |_| calls += 1).unwrap();
    assert!(groups.is_empty());
    assert_eq!(calls, 0);
}

#[test]
fn reclaimable_of_a_group_is_size_times_extra_copies() {
    let file = |name: &str| DuplicateFile {
        path: PathBuf::from(name),
        modified: 0,
    };
    let group = DuplicateGroup {
        size: 10,
        files: vec![file("a"), file("b"), file("c")],
    };
    assert_eq!(group.reclaimable(), 20);
    let empty = DuplicateGroup {
        size: 10,
        files: Vec::new(),
    };
    assert_eq!(empty.reclaimable(), 0);
}
