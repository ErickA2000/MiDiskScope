//! Aceptación de la Fase 2: nunca se borra una ruta de `ProtectedPaths`, aunque una regla la
//! encuentre. Solo se usan rutas protegidas que el usuario sin privilegios no puede modificar;
//! con permisos de superusuario los tests no hacen nada.

use std::path::Path;
use std::time::Duration;

use super::*;
use crate::rules::{Places, Rule};

#[cfg(target_os = "linux")]
fn is_root() -> bool {
    use std::os::unix::fs::MetadataExt as _;
    fs::metadata("/proc/self").is_ok_and(|m| m.uid() == 0)
}

fn rule(source: &str) -> Rule {
    Rule::parse(source).unwrap().remove(0)
}

fn analysis_of(rule: Rule, units: Vec<Unit>) -> RuleAnalysis {
    RuleAnalysis {
        rule,
        groups: Vec::new(),
        units,
        open_app: None,
        is_unknown: false,
    }
}

fn unit(path: &Path) -> Unit {
    Unit {
        path: path.to_owned(),
        size: 1,
        files: 1,
        min_age: Duration::ZERO,
        trash_info: None,
    }
}

const SIMPLE: &str = "[[rule]]\nid = \"r\"\nrisk = \"low\"\n";

fn run(analysis: &[RuleAnalysis], protected: &ProtectedPaths) -> CleanOutcome {
    clean(
        analysis,
        DeleteMode::Permanent,
        &Places::default(),
        protected,
        &CancelToken::new(),
        &|_| panic!("no debe pedir permisos"),
        &mut |_| {},
    )
}

#[cfg(target_os = "linux")]
#[test]
fn a_unit_on_a_protected_path_is_reported_as_protected_and_not_deleted() {
    if is_root() {
        return;
    }
    let target = Path::new("/usr/bin");
    let analysis = analysis_of(rule(SIMPLE), vec![unit(target)]);
    let outcome = run(&[analysis], &ProtectedPaths::for_this_system());

    assert!(target.exists());
    assert!(outcome.removed.is_empty());
    assert_eq!(outcome.size, 0);
    assert_eq!(outcome.incidents.len(), 1);
    assert_eq!(outcome.incidents[0].reason, Reason::Protected);
    assert_eq!(outcome.incidents[0].path.as_deref(), Some(target));
}

#[cfg(target_os = "linux")]
#[test]
fn a_unit_reached_through_a_symlink_to_a_protected_folder_is_protected() {
    if is_root() {
        return;
    }
    let dir = tempfile::TempDir::new().unwrap();
    let link = dir.path().join("link");
    std::os::unix::fs::symlink("/usr", &link).unwrap();
    let through = link.join("bin");
    let analysis = analysis_of(rule(SIMPLE), vec![unit(&through)]);
    let outcome = run(&[analysis], &ProtectedPaths::for_this_system());

    assert!(Path::new("/usr/bin").exists());
    assert!(outcome.removed.is_empty());
    assert_eq!(outcome.incidents[0].reason, Reason::Protected);
}

#[cfg(target_os = "linux")]
#[test]
fn a_rule_whose_home_is_inside_a_protected_folder_cleans_nothing() {
    if is_root() {
        return;
    }
    let source = format!("{SIMPLE}[[rule.target]]\npath = \"{{home}}/bin\"\n");
    let rules = vec![rule(&source)];
    let places = Places::for_home(Path::new("/usr"));
    let found = analyze(&rules, &places, SystemTime::now(), &CancelToken::new());
    assert!(!found[0].units.is_empty(), "la regla sí lo encuentra");

    let outcome = clean(
        &found,
        DeleteMode::Permanent,
        &places,
        &ProtectedPaths::for_this_system(),
        &CancelToken::new(),
        &|_| panic!("no debe pedir permisos"),
        &mut |_| {},
    );
    assert!(outcome.removed.is_empty());
    assert_eq!(outcome.size, 0);
    assert!(outcome
        .incidents
        .iter()
        .all(|i| i.reason == Reason::Protected));
    assert_eq!(outcome.count(false), found[0].units.len());
    assert!(Path::new("/usr/bin/env").exists() || Path::new("/usr/bin/sh").exists());
}

#[cfg(target_os = "linux")]
#[test]
fn preview_excludes_protected_units_of_a_rule() {
    let analysis = analysis_of(rule(SIMPLE), vec![unit(Path::new("/usr/bin"))]);
    let plan = preview_rules(
        &[analysis],
        DeleteMode::Permanent,
        &ProtectedPaths::for_this_system(),
    );
    assert!(plan.items.is_empty());
    assert_eq!(plan.excluded.len(), 1);
}
