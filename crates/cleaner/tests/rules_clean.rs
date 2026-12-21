//! `clean` con borrado permanente. Todo ocurre dentro de un `TempDir`: nunca se usa
//! `DeleteMode::ToTrash` en una ejecución real ni las reglas o carpetas del sistema.

mod common;

use std::fs;
use std::time::SystemTime;

use midiskscope_cleaner::{
    analyze, clean, CleanOutcome, CleanProgress, DeleteMode, Elevation, Reason, RuleAnalysis,
};
use midiskscope_core::{CancelToken, ProtectedPaths};

use common::*;

fn no_elevation(_: &[midiskscope_cleaner::AdminTask]) -> Elevation {
    panic!("no debe pedir permisos")
}

fn run(
    analysis: &[RuleAnalysis],
    home: &tempfile::TempDir,
    cancel: &CancelToken,
) -> (CleanOutcome, Vec<CleanProgress>) {
    let mut progress = Vec::new();
    let outcome = clean(
        analysis,
        DeleteMode::Permanent,
        &places(home),
        &ProtectedPaths::default(),
        cancel,
        &no_elevation,
        &mut |p| progress.push(p),
    );
    (outcome, progress)
}

fn run_now(analysis: &[RuleAnalysis], home: &tempfile::TempDir) -> CleanOutcome {
    run(analysis, home, &CancelToken::new()).0
}

#[test]
fn permanent_clean_removes_the_units_and_reports_size_and_removed() {
    let home = home();
    let app = cache(&home);
    write(app.join("a.txt"), 5);
    write(app.join("dir/b"), 3);
    write(app.join("dir/deep/c"), 4);
    let found = analyze_now(APP_RULE, &home);
    let outcome = run_now(&found, &home);

    assert_eq!(outcome.size, 12);
    assert!(outcome.incidents.is_empty());
    let mut removed = outcome.removed.clone();
    removed.sort();
    assert_eq!(removed, [app.join("a.txt"), app.join("dir")]);
    assert!(!app.join("a.txt").exists() && !app.join("dir").exists());
    assert!(app.exists(), "la carpeta de la regla se conserva");
}

#[test]
fn clean_reports_progress_up_to_the_total() {
    let home = home();
    for name in ["a", "b", "c"] {
        write(cache(&home).join(name), 2);
    }
    let found = analyze_now(APP_RULE, &home);
    let (_, progress) = run(&found, &home, &CancelToken::new());
    let first = progress.first().unwrap();
    let last = progress.last().unwrap();
    assert_eq!((first.done, first.total), (0, 3));
    assert_eq!((last.done, last.total, last.size), (3, 3, 6));
    assert!(progress.windows(2).all(|w| w[0].done <= w[1].done));
}

#[test]
fn clean_with_nothing_selected_does_nothing() {
    let home = home();
    let outcome = run_now(&[], &home);
    assert_eq!(outcome, CleanOutcome::default());
}

#[test]
fn an_item_deleted_after_the_analysis_is_not_an_incident() {
    let home = home();
    write(cache(&home).join("gone"), 5);
    write(cache(&home).join("stays"), 7);
    let found = analyze_now(APP_RULE, &home);
    fs::remove_file(cache(&home).join("gone")).unwrap();
    let outcome = run_now(&found, &home);
    assert!(outcome.incidents.is_empty());
    assert_eq!(outcome.removed, [cache(&home).join("stays")]);
    assert_eq!(outcome.size, 7);
}

#[cfg(unix)]
#[test]
fn symlinks_inside_an_entry_are_removed_but_never_followed() {
    let home = home();
    let outside = home.path().join("outside");
    write(outside.join("precious"), 100);
    let app = cache(&home);
    write(app.join("dir/x"), 1);
    std::os::unix::fs::symlink(&outside, app.join("dir/link")).unwrap();
    std::os::unix::fs::symlink(&outside, app.join("toplink")).unwrap();
    let found = analyze_now(APP_RULE, &home);
    let outcome = run_now(&found, &home);

    assert!(outside.join("precious").exists());
    assert!(!app.join("dir").exists() && fs::symlink_metadata(app.join("toplink")).is_err());
    assert!(outcome.incidents.is_empty());
}

#[cfg(unix)]
#[test]
fn an_entry_swapped_for_a_symlink_after_the_analysis_removes_only_the_link() {
    let home = home();
    let outside = home.path().join("outside");
    write(outside.join("precious"), 100);
    write(cache(&home).join("victim/x"), 1);
    let found = analyze_now(APP_RULE, &home);
    fs::remove_dir_all(cache(&home).join("victim")).unwrap();
    std::os::unix::fs::symlink(&outside, cache(&home).join("victim")).unwrap();
    run_now(&found, &home);
    assert!(outside.join("precious").exists());
}

#[cfg(target_os = "linux")]
#[test]
fn files_in_use_are_skipped_without_failing_and_the_rest_is_cleaned() {
    let home = home();
    let app = cache(&home);
    write(app.join("open.txt"), 4);
    write(app.join("free.txt"), 6);
    let found = analyze_now(APP_RULE, &home);
    let held = fs::File::open(app.join("open.txt")).unwrap();
    let outcome = run_now(&found, &home);
    drop(held);

    assert!(app.join("open.txt").exists());
    assert!(!app.join("free.txt").exists());
    assert_eq!(outcome.size, 6);
    assert_eq!(outcome.removed, [app.join("free.txt")]);
    assert_eq!(outcome.incidents.len(), 1);
    let incident = &outcome.incidents[0];
    assert_eq!(incident.reason, Reason::InUse);
    assert_eq!(incident.rule, "app");
    assert_eq!(
        incident.path.as_deref(),
        Some(app.join("open.txt").as_path())
    );
    assert_eq!((outcome.count(false), outcome.count(true)), (1, 0));
}

#[cfg(target_os = "linux")]
#[test]
fn a_folder_with_an_open_file_inside_is_skipped_whole() {
    let home = home();
    let app = cache(&home);
    write(app.join("dir/open"), 4);
    write(app.join("dir/other"), 4);
    let found = analyze_now(APP_RULE, &home);
    let held = fs::File::open(app.join("dir/open")).unwrap();
    let outcome = run_now(&found, &home);
    drop(held);
    assert!(app.join("dir/other").exists(), "no se borra a medias");
    assert_eq!(outcome.incidents[0].reason, Reason::InUse);
}

#[test]
fn items_changed_more_recently_than_min_age_are_skipped_as_in_use() {
    let home = home();
    write(cache(&home).join("fresh"), 3);
    let source = with_target("min-age-hours = 24");
    // El análisis con un reloj adelantado la da por vieja; `clean` usa la hora real.
    let later = SystemTime::now() + std::time::Duration::from_secs(48 * 3600);
    let found = analyze(&rules(&source), &places(&home), later, &CancelToken::new());
    assert_eq!(found[0].units.len(), 1);
    let outcome = run_now(&found, &home);
    assert!(cache(&home).join("fresh").exists());
    assert_eq!(outcome.size, 0);
    assert!(outcome.removed.is_empty());
    assert_eq!(outcome.incidents[0].reason, Reason::InUse);
}

#[cfg(unix)]
#[test]
fn a_folder_that_forbids_deleting_is_permission_denied_and_the_rest_continues() {
    if is_root() {
        return;
    }
    let home = home();
    let app = cache(&home);
    write(app.join("locked/inner"), 5);
    write(app.join("normal"), 9);
    let found = analyze_now(APP_RULE, &home);
    set_mode(&app.join("locked"), 0o555);
    let outcome = run_now(&found, &home);
    set_mode(&app.join("locked"), 0o755);

    assert!(app.join("locked/inner").exists());
    assert!(!app.join("normal").exists());
    assert_eq!(outcome.removed, [app.join("normal")]);
    assert_eq!(outcome.size, 9);
    assert_eq!(outcome.incidents.len(), 1);
    assert_eq!(outcome.incidents[0].reason, Reason::PermissionDenied);
    assert!(!Reason::PermissionDenied.is_error());
}

#[test]
fn a_cancelled_clean_removes_nothing_and_reports_cancelled() {
    let home = home();
    write(cache(&home).join("a"), 1);
    write(cache(&home).join("b"), 1);
    let found = analyze_now(APP_RULE, &home);
    let cancel = CancelToken::new();
    cancel.cancel();
    let (outcome, _) = run(&found, &home, &cancel);
    assert!(cache(&home).join("a").exists() && cache(&home).join("b").exists());
    assert!(outcome.removed.is_empty());
    assert_eq!(outcome.incidents.len(), 1);
    assert_eq!(outcome.incidents[0].reason, Reason::Cancelled);
    assert_eq!(outcome.incidents[0].path, None);
}

#[test]
fn cancelling_midway_keeps_what_was_already_removed() {
    let home = home();
    for name in ["a", "b", "c"] {
        write(cache(&home).join(name), 1);
    }
    let found = analyze_now(APP_RULE, &home);
    let cancel = CancelToken::new();
    let trigger = cancel.clone();
    let outcome = clean(
        &found,
        DeleteMode::Permanent,
        &places(&home),
        &ProtectedPaths::default(),
        &cancel,
        &no_elevation,
        &mut |p| {
            if p.done == 1 {
                trigger.cancel();
            }
        },
    );
    assert_eq!(outcome.removed.len(), 1);
    let left = fs::read_dir(cache(&home)).unwrap().count();
    assert_eq!(left, 2);
    assert!(outcome
        .incidents
        .iter()
        .any(|i| i.reason == Reason::Cancelled));
}

/// En Windows `kind = "trash"` vacía la papelera real: estos tests son solo de unix.
#[cfg(unix)]
const TRASH: &str = r#"
[[rule]]
id = "trash"
kind = "trash"
risk = "medium"
[[rule.target]]
path = "{data}/Trash/files"
"#;

#[cfg(unix)]
#[test]
fn emptying_the_trash_also_removes_the_trashinfo_files() {
    let home = home();
    let trash = home.path().join(".local/share/Trash");
    write(trash.join("files/old.txt"), 8);
    write(trash.join("files/folder/x"), 4);
    write(trash.join("info/old.txt.trashinfo"), 1);
    write(trash.join("info/folder.trashinfo"), 1);
    write(trash.join("info/unrelated.trashinfo"), 1);
    let found = analyze_now(TRASH, &home);
    let outcome = run_now(&found, &home);

    assert_eq!(outcome.size, 12);
    assert!(!trash.join("files/old.txt").exists() && !trash.join("files/folder").exists());
    assert!(!trash.join("info/old.txt.trashinfo").exists());
    assert!(!trash.join("info/folder.trashinfo").exists());
    assert!(trash.join("info/unrelated.trashinfo").exists());
}

#[cfg(target_os = "linux")]
#[test]
fn a_trashinfo_is_kept_when_its_item_could_not_be_removed() {
    let home = home();
    let trash = home.path().join(".local/share/Trash");
    write(trash.join("files/open.txt"), 8);
    write(trash.join("info/open.txt.trashinfo"), 1);
    let found = analyze_now(TRASH, &home);
    let held = fs::File::open(trash.join("files/open.txt")).unwrap();
    run_now(&found, &home);
    drop(held);
    assert!(trash.join("info/open.txt.trashinfo").exists());
    assert!(trash.join("files/open.txt").exists());
}

#[cfg(target_os = "linux")]
#[test]
fn a_rule_whose_app_is_running_is_not_cleaned() {
    let home = home();
    write(cache(&home).join("a"), 5);
    let name = own_process_name();
    let source = format!("{APP_RULE}\n[rule.app]\nname = \"Tests\"\nprocesses = [\"{name}\"]\n");
    let found = analyze_now(&source, &home);
    assert!(!found[0].is_selectable());
    let outcome = run_now(&found, &home);

    assert!(cache(&home).join("a").exists());
    assert_eq!(outcome.size, 0);
    assert_eq!(outcome.incidents.len(), 1);
    assert_eq!(outcome.incidents[0].reason, Reason::AppOpen("Tests".into()));
    assert_eq!(outcome.incidents[0].path, None);
    assert!(!outcome.incidents[0].reason.is_error());
}

#[test]
fn several_skipped_items_of_one_rule_are_grouped_in_one_incident() {
    let home = home();
    let app = cache(&home);
    write(app.join("dir/a"), 1);
    write(app.join("dir/b"), 1);
    let source = with_target("select = \"files\"\nmin-age-hours = 1");
    let later = SystemTime::now() + std::time::Duration::from_secs(3 * 3600);
    let found = analyze(&rules(&source), &places(&home), later, &CancelToken::new());
    let outcome = run_now(&found, &home);
    assert_eq!(outcome.incidents.len(), 1);
    assert_eq!(outcome.incidents[0].count, 2);
    assert_eq!(outcome.incidents[0].path, Some(app.join("dir")));
}
