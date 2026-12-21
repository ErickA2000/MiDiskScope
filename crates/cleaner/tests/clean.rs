//! Todos los borrados ocurren dentro de un `TempDir`; nunca se usa `DeleteMode::ToTrash`.

use std::fs;
use std::path::{Path, PathBuf};

use midiskscope_cleaner::{
    execute, preview, CleanFailure, CleanItem, CleanPlan, DeleteMode, FailureReason,
};
use midiskscope_core::{CancelToken, ProtectedPaths};
use tempfile::TempDir;

fn item(path: impl Into<PathBuf>, size: u64) -> CleanItem {
    CleanItem {
        path: path.into(),
        size,
    }
}

fn plan(items: Vec<CleanItem>) -> CleanPlan {
    CleanPlan {
        items,
        excluded: Vec::new(),
    }
}

fn permanent(plan: CleanPlan, protected: &ProtectedPaths) -> midiskscope_cleaner::CleanReport {
    execute(plan, DeleteMode::Permanent, protected, &CancelToken::new())
}

/// Ruta protegida que además no existe: ejecutar el borrado no puede dañar nada.
fn protected_missing_path() -> PathBuf {
    PathBuf::from("/usr/midiskscope-test-inexistente-0f3a9c")
}

#[test]
fn preview_separates_protected_paths_from_deletable_ones() {
    let dir = TempDir::new().unwrap();
    let ok = dir.path().join("ok.txt");
    let protected = protected_missing_path();
    let plan = preview(
        vec![item(&ok, 10), item(&protected, 99)],
        &ProtectedPaths::for_this_system(),
    );
    assert_eq!(plan.items, vec![item(&ok, 10)]);
    assert_eq!(plan.excluded, vec![item(&protected, 99)]);
    assert_eq!(plan.total_size(), 10);
}

#[test]
fn preview_treats_relative_and_parent_paths_as_protected() {
    let dir = TempDir::new().unwrap();
    let escaping = dir.path().join("..").join("x");
    let plan = preview(
        vec![item("relativa.txt", 1), item(escaping, 2)],
        &ProtectedPaths::default(),
    );
    assert!(plan.items.is_empty());
    assert_eq!(plan.excluded.len(), 2);
}

#[test]
fn preview_does_not_touch_the_disk() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("a.txt");
    fs::write(&file, "x").unwrap();
    preview(vec![item(&file, 1)], &ProtectedPaths::default());
    assert!(file.exists());
}

#[test]
fn empty_plan_has_zero_total_and_an_empty_report() {
    let plan = CleanPlan::default();
    assert_eq!(plan.total_size(), 0);
    let report = permanent(plan, &ProtectedPaths::default());
    assert!(report.done.is_empty() && report.failed.is_empty());
    assert_eq!(report.done_size(), 0);
}

#[test]
fn permanent_delete_removes_a_file_and_a_folder_with_content() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("a.txt");
    let folder = dir.path().join("carpeta");
    fs::write(&file, "hola").unwrap();
    fs::create_dir_all(folder.join("dentro/mas")).unwrap();
    fs::write(folder.join("dentro/mas/b.bin"), "datos").unwrap();
    let keep = dir.path().join("keep.txt");
    fs::write(&keep, "no tocar").unwrap();

    let report = permanent(
        plan(vec![item(&file, 4), item(&folder, 5)]),
        &ProtectedPaths::default(),
    );

    assert!(report.failed.is_empty());
    assert_eq!(report.done.len(), 2);
    assert!(!file.exists() && !folder.exists());
    assert!(keep.exists());
}

#[test]
fn report_bytes_add_up_only_the_deleted_items() {
    let dir = TempDir::new().unwrap();
    let a = dir.path().join("a");
    let b = dir.path().join("b");
    fs::write(&a, "x").unwrap();
    fs::write(&b, "x").unwrap();
    let missing = dir.path().join("missing");
    let report = permanent(
        plan(vec![item(&a, 100), item(&missing, 7000), item(&b, 20)]),
        &ProtectedPaths::default(),
    );
    assert_eq!(report.done_size(), 120);
}

#[cfg(unix)]
#[test]
fn symlink_is_deleted_without_following_it() {
    let dir = TempDir::new().unwrap();
    let target = dir.path().join("target");
    fs::create_dir(&target).unwrap();
    fs::write(target.join("precious.txt"), "valioso").unwrap();
    let file_target = dir.path().join("file.txt");
    fs::write(&file_target, "valioso").unwrap();
    let dir_link = dir.path().join("link-dir");
    let file_link = dir.path().join("link-file");
    std::os::unix::fs::symlink(&target, &dir_link).unwrap();
    std::os::unix::fs::symlink(&file_target, &file_link).unwrap();

    let report = permanent(
        plan(vec![item(&dir_link, 0), item(&file_link, 0)]),
        &ProtectedPaths::default(),
    );

    assert_eq!(report.done.len(), 2);
    assert!(fs::symlink_metadata(&dir_link).is_err());
    assert!(fs::symlink_metadata(&file_link).is_err());
    assert!(target.join("precious.txt").exists());
    assert!(file_target.exists());
}

#[cfg(unix)]
#[test]
fn broken_symlink_can_be_deleted() {
    let dir = TempDir::new().unwrap();
    let link = dir.path().join("dangling");
    std::os::unix::fs::symlink(dir.path().join("nada"), &link).unwrap();
    let report = permanent(plan(vec![item(&link, 0)]), &ProtectedPaths::default());
    assert_eq!(report.done.len(), 1);
    assert!(fs::symlink_metadata(&link).is_err());
}

#[test]
fn missing_path_fails_without_aborting_the_rest() {
    let dir = TempDir::new().unwrap();
    let before = dir.path().join("a.txt");
    let after = dir.path().join("z.txt");
    let missing = dir.path().join("missing.txt");
    fs::write(&before, "x").unwrap();
    fs::write(&after, "x").unwrap();

    let report = permanent(
        plan(vec![item(&before, 1), item(&missing, 2), item(&after, 3)]),
        &ProtectedPaths::default(),
    );

    assert_eq!(report.done, vec![item(&before, 1), item(&after, 3)]);
    assert_eq!(report.failed.len(), 1);
    let CleanFailure {
        item: failed,
        reason,
    } = &report.failed[0];
    assert_eq!(failed.path, missing);
    assert!(matches!(reason, FailureReason::Error(message) if !message.is_empty()));
    assert!(!before.exists() && !after.exists());
}

#[test]
fn cancelled_token_deletes_nothing_and_marks_every_item() {
    let dir = TempDir::new().unwrap();
    let a = dir.path().join("a.txt");
    let b = dir.path().join("b.txt");
    fs::write(&a, "x").unwrap();
    fs::write(&b, "x").unwrap();
    let cancel = CancelToken::new();
    cancel.cancel();

    let report = execute(
        plan(vec![item(&a, 1), item(&b, 1)]),
        DeleteMode::Permanent,
        &ProtectedPaths::default(),
        &cancel,
    );

    assert!(report.done.is_empty());
    assert_eq!(report.failed.len(), 2);
    assert!(report
        .failed
        .iter()
        .all(|f| f.reason == FailureReason::Cancelled));
    assert!(a.exists() && b.exists());
}

#[test]
fn plan_with_a_protected_path_is_not_executed_for_that_item() {
    let dir = TempDir::new().unwrap();
    let ok = dir.path().join("ok.txt");
    fs::write(&ok, "x").unwrap();
    let protected = protected_missing_path();

    let report = permanent(
        plan(vec![item(&protected, 50), item(&ok, 1)]),
        &ProtectedPaths::for_this_system(),
    );

    assert_eq!(report.failed.len(), 1);
    assert_eq!(report.failed[0].item.path, protected);
    assert_eq!(report.failed[0].reason, FailureReason::Protected);
    assert_eq!(report.done, vec![item(&ok, 1)]);
    assert_eq!(report.done_size(), 1);
}

#[test]
fn protection_is_rechecked_even_if_the_plan_skipped_the_preview() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("a.txt");
    fs::write(&file, "x").unwrap();
    // Una ruta relativa siempre se considera protegida y, al no ser absoluta, no puede
    // resolverse a nada del disco real aunque el borrado se intentara.
    let relative = Path::new("a.txt");
    let report = permanent(plan(vec![item(relative, 1)]), &ProtectedPaths::default());
    assert_eq!(report.failed[0].reason, FailureReason::Protected);
    assert!(file.exists());
}
