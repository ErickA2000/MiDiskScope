//! Reglas con permisos de administrador. El auxiliar nunca se lanza: `elevate` se inyecta y,
//! cuando hace falta, borra dentro del `TempDir` lo que haría el auxiliar.

mod common;

use std::cell::RefCell;
use std::fs;

use midiskscope_cleaner::{
    clean, AdminTask, CleanOutcome, DeleteMode, Elevation, Reason, RuleAnalysis,
};
use midiskscope_core::{CancelToken, ProtectedPaths};
use tempfile::TempDir;

use common::*;

const RULES: &str = r#"
[[rule]]
id = "user"
risk = "low"
[[rule.target]]
path = "{cache}/app"

[[rule]]
id = "apt"
risk = "low"
admin = "apt-cache"
[[rule.target]]
path = "{home}/apt"
select = "files"

[[rule]]
id = "journal"
risk = "medium"
admin = "journal"
[[rule.target]]
path = "{home}/journal"
select = "files"
"#;

/// En Windows esta regla mira la papelera real: solo se usa en unix.
#[cfg(unix)]
const TRASH: &str = r#"
[[rule]]
id = "trash"
kind = "trash"
risk = "medium"
[[rule.target]]
path = "{data}/Trash/files"
"#;

fn setup() -> (TempDir, Vec<RuleAnalysis>) {
    let home = home();
    write(cache(&home).join("u"), 1);
    write(home.path().join("apt/a.deb"), 100);
    write(home.path().join("journal/j.journal"), 1000);
    let analysis = analyze_now(RULES, &home);
    assert_eq!(analysis.len(), 3);
    (home, analysis)
}

fn pick(analysis: &[RuleAnalysis], ids: &[&str]) -> Vec<RuleAnalysis> {
    let wanted = |a: &&RuleAnalysis| ids.contains(&a.rule.id.as_str());
    analysis.iter().filter(wanted).cloned().collect()
}

fn run(
    analysis: &[RuleAnalysis],
    mode: DeleteMode,
    home: &TempDir,
    cancel: &CancelToken,
    elevate: &dyn Fn(&[AdminTask]) -> Elevation,
) -> CleanOutcome {
    clean(
        analysis,
        mode,
        &places(home),
        &ProtectedPaths::default(),
        cancel,
        elevate,
        &mut |_| {},
    )
}

fn incident<'a>(outcome: &'a CleanOutcome, rule: &str) -> Vec<&'a Reason> {
    let all = outcome.incidents.iter();
    all.filter(|i| i.rule == rule).map(|i| &i.reason).collect()
}

#[test]
fn elevate_is_called_once_with_every_admin_task() {
    let (home, analysis) = setup();
    let calls = RefCell::new(Vec::new());
    let elevate = |tasks: &[AdminTask]| {
        calls.borrow_mut().push(tasks.to_vec());
        // Lo que haría el auxiliar.
        fs::remove_file(home.path().join("apt/a.deb")).unwrap();
        fs::remove_file(home.path().join("journal/j.journal")).unwrap();
        Elevation::Done { failed: vec![] }
    };
    let selected = pick(&analysis, &["user", "apt", "journal"]);
    let outcome = run(
        &selected,
        DeleteMode::Permanent,
        &home,
        &CancelToken::new(),
        &elevate,
    );

    assert_eq!(
        *calls.borrow(),
        [vec![AdminTask::AptCache, AdminTask::Journal]]
    );
    assert!(outcome.incidents.is_empty());
    assert_eq!(outcome.size, 1 + 100 + 1000);
    assert!(outcome.removed.contains(&home.path().join("apt/a.deb")));
    assert!(outcome
        .removed
        .contains(&home.path().join("journal/j.journal")));
    assert!(!cache(&home).join("u").exists());
}

#[test]
fn denied_marks_every_admin_rule_and_the_rest_is_cleaned() {
    let (home, analysis) = setup();
    let selected = pick(&analysis, &["user", "apt", "journal"]);
    let outcome = run(
        &selected,
        DeleteMode::Permanent,
        &home,
        &CancelToken::new(),
        &|_| Elevation::Denied,
    );
    assert!(
        !cache(&home).join("u").exists(),
        "la regla normal se limpia"
    );
    assert!(home.path().join("apt/a.deb").exists());
    assert!(home.path().join("journal/j.journal").exists());
    assert_eq!(incident(&outcome, "apt"), [&Reason::PermissionDenied]);
    assert_eq!(incident(&outcome, "journal"), [&Reason::PermissionDenied]);
    assert!(incident(&outcome, "user").is_empty());
    assert!(outcome.incidents.iter().all(|i| i.path.is_none()));
    assert_eq!(outcome.size, 1);
}

#[test]
fn missing_helper_and_errors_are_reported_as_errors() {
    let (home, analysis) = setup();
    let selected = pick(&analysis, &["apt"]);
    let cancel = CancelToken::new();
    let no_helper = run(&selected, DeleteMode::Permanent, &home, &cancel, &|_| {
        Elevation::NoHelper
    });
    assert_eq!(incident(&no_helper, "apt"), [&Reason::NoHelper]);
    assert_eq!(no_helper.count(true), 1);

    let failed = run(&selected, DeleteMode::Permanent, &home, &cancel, &|_| {
        Elevation::Error("boom".into())
    });
    assert_eq!(incident(&failed, "apt"), [&Reason::Error("boom".into())]);
    assert!(home.path().join("apt/a.deb").exists());
}

#[test]
fn done_with_failed_tasks_only_flags_those_rules() {
    let (home, analysis) = setup();
    let selected = pick(&analysis, &["apt", "journal"]);
    let elevate = |_: &[AdminTask]| {
        fs::remove_file(home.path().join("apt/a.deb")).unwrap();
        Elevation::Done {
            failed: vec![AdminTask::Journal],
        }
    };
    let outcome = run(
        &selected,
        DeleteMode::Permanent,
        &home,
        &CancelToken::new(),
        &elevate,
    );
    assert!(incident(&outcome, "apt").is_empty());
    assert_eq!(
        incident(&outcome, "journal"),
        [&Reason::Error(String::new())]
    );
    assert_eq!(outcome.size, 100, "solo lo que ha desaparecido");
    assert_eq!(outcome.removed, [home.path().join("apt/a.deb")]);
}

#[test]
fn elevate_is_not_called_without_admin_rules() {
    let (home, analysis) = setup();
    let selected = pick(&analysis, &["user"]);
    let calls = RefCell::new(0);
    let elevate = |_: &[AdminTask]| {
        *calls.borrow_mut() += 1;
        Elevation::Denied
    };
    let outcome = run(
        &selected,
        DeleteMode::Permanent,
        &home,
        &CancelToken::new(),
        &elevate,
    );
    assert_eq!(*calls.borrow(), 0);
    assert!(outcome.incidents.is_empty());
}

#[cfg(unix)]
#[test]
fn with_trash_mode_admin_and_trash_rules_are_skipped_and_elevate_is_not_called() {
    // Solo reglas que ToTrash omite: nada llega a la papelera real.
    let (home, mut analysis) = setup();
    write(home.path().join(".local/share/Trash/files/t"), 10);
    analysis.extend(analyze_now(TRASH, &home));
    let selected = pick(&analysis, &["apt", "journal", "trash"]);
    let calls = RefCell::new(0);
    let elevate = |_: &[AdminTask]| {
        *calls.borrow_mut() += 1;
        Elevation::Done { failed: vec![] }
    };
    let outcome = run(
        &selected,
        DeleteMode::ToTrash,
        &home,
        &CancelToken::new(),
        &elevate,
    );
    assert_eq!(*calls.borrow(), 0);
    assert_eq!(outcome, CleanOutcome::default());
    assert!(home.path().join("apt/a.deb").exists());
    assert!(home.path().join(".local/share/Trash/files/t").exists());
}

#[test]
fn a_cancelled_clean_does_not_ask_for_permissions() {
    let (home, analysis) = setup();
    let selected = pick(&analysis, &["apt", "journal"]);
    let cancel = CancelToken::new();
    cancel.cancel();
    let outcome = run(&selected, DeleteMode::Permanent, &home, &cancel, &|_| {
        panic!("no debe pedir permisos")
    });
    assert_eq!(incident(&outcome, "apt"), [&Reason::Cancelled]);
    assert_eq!(incident(&outcome, "journal"), [&Reason::Cancelled]);
    assert!(home.path().join("apt/a.deb").exists());
}
