use std::fs;
use std::path::Path;

use midiskscope_cleaner::Rule;

use super::*;

const RULES: &str = r#"
[[rule]]
id = "a-default"
risk = "low"
selected = true
[[rule.target]]
path = "{home}/a"

[[rule]]
id = "b-optional"
risk = "high"
[[rule.target]]
path = "{home}/b"

[[rule]]
id = "c-admin"
risk = "medium"
selected = true
admin = "apt-cache"
[[rule.target]]
path = "{home}/c"
"#;

/// Analiza las reglas de prueba sobre un home temporal con algo en cada carpeta.
fn analyses(home: &Path) -> Vec<RuleAnalysis> {
    for name in ["a", "b", "c"] {
        fs::create_dir_all(home.join(name)).unwrap();
        fs::write(home.join(name).join("file"), vec![0; 2048]).unwrap();
    }
    let rules = Rule::parse(RULES).unwrap();
    let places = Places::for_home(home);
    analyze(&rules, &places, SystemTime::now(), &CancelToken::new())
}

fn args(rules: &[&str], all: bool, admin: bool) -> RunArgs {
    RunArgs {
        rules: rules.iter().map(|id| id.to_string()).collect(),
        all,
        admin,
        json: false,
        deletion: Deletion::default(),
    }
}

fn ids(chosen: Vec<&RuleAnalysis>) -> Vec<&str> {
    chosen.into_iter().map(|a| a.rule.id.as_str()).collect()
}

#[test]
fn by_default_runs_the_rules_selected_by_default_without_admin_ones() {
    let home = tempfile::tempdir().unwrap();
    let analyses = analyses(home.path());
    assert_eq!(
        ids(choose(&args(&[], false, false), &analyses).unwrap()),
        ["a-default"]
    );
    assert_eq!(
        ids(choose(&args(&[], false, true), &analyses).unwrap()),
        ["a-default", "c-admin"]
    );
}

#[test]
fn all_and_named_rules() {
    let home = tempfile::tempdir().unwrap();
    let analyses = analyses(home.path());
    assert_eq!(
        ids(choose(&args(&[], true, false), &analyses).unwrap()),
        ["a-default", "b-optional"]
    );
    assert_eq!(
        ids(choose(&args(&["b-optional"], false, false), &analyses).unwrap()),
        ["b-optional"]
    );
    // Una regla de administrador nombrada sigue necesitando --admin.
    assert!(choose(&args(&["c-admin"], false, false), &analyses)
        .unwrap()
        .is_empty());
}

#[test]
fn an_unknown_rule_is_an_error() {
    let home = tempfile::tempdir().unwrap();
    let analyses = analyses(home.path());
    let Err(crate::Failure(message)) = choose(&args(&["nope"], false, false), &analyses) else {
        panic!("an unknown rule was accepted");
    };
    assert!(message.contains("`nope`"), "{message}");
}

#[test]
fn the_list_shows_every_rule_with_its_size_and_notes() {
    let home = tempfile::tempdir().unwrap();
    let analyses = analyses(home.path());
    let text = list(&analyses);
    let line = |id: &str| text.lines().find(|l| l.starts_with(id)).unwrap().to_owned();
    assert!(line("a-default").contains("low"), "{text}");
    assert!(line("a-default").contains("yes"), "{text}");
    assert!(line("c-admin").ends_with("needs admin"), "{text}");
    assert!(!line("b-optional").contains("yes"), "{text}");
    assert!(text.ends_with(&format!("Total: {}\n", size(3 * analyses[0].size()))));
    let json = midiskscope_cleaner::analysis_json(&analyses[2]);
    assert_eq!(json["admin"], true);
    assert_eq!(json["permanent_only"], true);
}

#[test]
fn choosing_rules_never_deletes_anything() {
    let home = tempfile::tempdir().unwrap();
    let analyses = analyses(home.path());
    let _ = choose(&args(&[], true, true), &analyses);
    let _ = list(&analyses);
    assert!(home.path().join("a/file").exists());
    assert!(home.path().join("b/file").exists());
}

#[test]
fn a_cancelled_analysis_neither_lists_nor_cleans() {
    let cancel = CancelToken::new();
    cancel.cancel();
    let command = CleanCommand::List(crate::Common::default());
    let failure = run(&command, &cancel).unwrap_err();
    assert_eq!(failure.0, crate::Failure::cancelled().0);
}
