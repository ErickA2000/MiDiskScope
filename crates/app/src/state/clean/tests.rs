//! Limpieza en `AppState`. Solo `DeleteMode::Permanent` y reglas propias sobre un `TempDir`:
//! nunca se leen ni se limpian las reglas o carpetas del sistema, ni se usa la papelera.

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::{Entity, TestAppContext};
use midiskscope_cleaner::Reason;
use tempfile::TempDir;

use super::*;

const RULES: &str = r#"
[[rule]]
id = "low"
risk = "low"
selected = true
[[rule.target]]
path = "{cache}/app"

[[rule]]
id = "other"
risk = "medium"
[[rule.target]]
path = "{cache}/other"

[[rule]]
id = "high"
risk = "high"
[[rule.target]]
path = "{cache}/risky"

[[rule]]
id = "empty"
risk = "low"
selected = true
[[rule.target]]
path = "{cache}/empty"

[[rule]]
id = "apt"
risk = "low"
admin = "apt-cache"
[[rule.target]]
path = "{home}/apt"
"#;

fn write(path: impl AsRef<Path>, bytes: usize) {
    let path = path.as_ref();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![b'x'; bytes]).unwrap();
}

/// home/.cache/{app/{a 10, b/c 20}, other/o 5, risky/r 7, empty/}, home/apt/p.deb 100
fn home() -> TempDir {
    let home = TempDir::new().unwrap();
    let cache = home.path().join(".cache");
    write(cache.join("app/a"), 10);
    write(cache.join("app/b/c"), 20);
    write(cache.join("other/o"), 5);
    write(cache.join("risky/r"), 7);
    fs::create_dir_all(cache.join("empty")).unwrap();
    write(home.path().join("apt/p.deb"), 100);
    home
}

fn new_state(cx: &mut TestAppContext, home: &TempDir) -> Entity<AppState> {
    cx.executor().allow_parking();
    let state = cx.new(AppState::new);
    let rules = Rule::parse(RULES).unwrap();
    let places = Places::for_home(home.path());
    state.update(cx, |s, _| s.clean = CleanState::for_test(rules, places));
    state
}

fn wait_until(cx: &mut TestAppContext, state: &Entity<AppState>, done: impl Fn(&AppState) -> bool) {
    for _ in 0..10_000 {
        cx.run_until_parked();
        if state.read_with(cx, |s, _| done(s)) {
            return;
        }
        std::thread::yield_now();
    }
    panic!("la tarea no terminó");
}

fn analyze_and_wait(cx: &mut TestAppContext, state: &Entity<AppState>) {
    state.update(cx, |s, cx| s.analyze(cx));
    wait_until(cx, state, |s| {
        s.clean.analyzing.is_none() && s.clean.analysis.is_some()
    });
}

fn selected_ids(cx: &mut TestAppContext, state: &Entity<AppState>) -> Vec<String> {
    state.read_with(cx, |s, _| {
        let mut ids: Vec<_> = s
            .clean
            .selected()
            .iter()
            .map(|a| a.rule.id.clone())
            .collect();
        ids.sort();
        ids
    })
}

fn pick(cx: &mut TestAppContext, state: &Entity<AppState>, ids: &[&str]) -> Vec<Arc<RuleAnalysis>> {
    state.read_with(cx, |s, _| {
        let all = s.clean.analysis.iter().flatten();
        all.filter(|a| ids.contains(&a.rule.id.as_str()))
            .cloned()
            .collect()
    })
}

fn clean_and_wait(
    cx: &mut TestAppContext,
    state: &Entity<AppState>,
    rules: Vec<Arc<RuleAnalysis>>,
) {
    state.update(cx, |s, cx| s.clean(rules, DeleteMode::Permanent, cx));
    wait_until(cx, state, |s| {
        s.clean.running.is_none() && s.clean.result.is_some() && s.clean.analyzing.is_none()
    });
}

fn cleaned_events(cx: &mut TestAppContext, state: &Entity<AppState>) -> Rc<RefCell<usize>> {
    let count = Rc::new(RefCell::new(0));
    let sink = count.clone();
    cx.update(|cx| {
        cx.subscribe(state, move |_, event: &StateEvent, _| {
            if matches!(event, StateEvent::Cleaned) {
                *sink.borrow_mut() += 1;
            }
        })
        .detach();
    });
    count
}

fn cache(home: &TempDir) -> PathBuf {
    home.path().join(".cache")
}

#[gpui_kit::test]
fn default_state_does_not_use_system_rules_in_tests(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let state = cx.new(AppState::new);
    state.update(cx, |s, cx| s.analyze(cx));
    wait_until(cx, &state, |s| s.clean.analysis.is_some());
    state.read_with(cx, |s, _| {
        assert!(s.clean.analysis.as_ref().unwrap().is_empty());
        assert_eq!(s.clean.total_size(), Some(0));
    });
}

#[gpui_kit::test]
fn nothing_is_analyzed_until_asked(cx: &mut TestAppContext) {
    let home = home();
    let state = new_state(cx, &home);
    state.read_with(cx, |s, _| {
        assert!(s.clean.analysis.is_none() && s.clean.analyzed_at.is_none());
        assert_eq!(s.clean.total_size(), None);
        assert!(s.clean.selected().is_empty());
    });
}

#[gpui_kit::test]
fn default_selection_is_the_selectable_rules_marked_in_the_toml(cx: &mut TestAppContext) {
    let home = home();
    let state = new_state(cx, &home);
    analyze_and_wait(cx, &state);
    // `empty` está marcada pero no hay nada que limpiar; `other` y `high` no están marcadas.
    assert_eq!(selected_ids(cx, &state), ["low"]);
    state.read_with(cx, |s, _| {
        let analysis = s.clean.analysis.as_ref().unwrap();
        assert_eq!(analysis.len(), 5);
        assert!(s.clean.analyzed_at.is_some());
        assert_eq!(s.clean.total_size(), Some(30 + 5 + 7 + 100));
    });
}

#[gpui_kit::test]
fn selection_is_kept_when_analyzing_again(cx: &mut TestAppContext) {
    let home = home();
    let state = new_state(cx, &home);
    analyze_and_wait(cx, &state);
    state.update(cx, |s, cx| {
        s.set_rule_selected("low", false, cx);
        s.set_rule_selected("high", true, cx);
    });
    assert_eq!(selected_ids(cx, &state), ["high"]);
    analyze_and_wait(cx, &state);
    assert_eq!(selected_ids(cx, &state), ["high"]);
}

#[gpui_kit::test]
fn select_all_marks_every_rule_except_high_risk_and_none_clears(cx: &mut TestAppContext) {
    let home = home();
    let state = new_state(cx, &home);
    analyze_and_wait(cx, &state);
    state.update(cx, |s, cx| s.set_all_rules_selected(true, cx));
    assert_eq!(selected_ids(cx, &state), ["apt", "low", "other"]);
    state.update(cx, |s, cx| s.set_rule_selected("high", true, cx));
    assert!(selected_ids(cx, &state).contains(&"high".to_owned()));
    state.update(cx, |s, cx| s.set_all_rules_selected(false, cx));
    assert!(selected_ids(cx, &state).is_empty());
}

#[gpui_kit::test]
fn clean_removes_files_adds_freed_emits_cleaned_and_analyzes_again(cx: &mut TestAppContext) {
    let home = home();
    let state = new_state(cx, &home);
    let events = cleaned_events(cx, &state);
    analyze_and_wait(cx, &state);
    let rules = pick(cx, &state, &["low"]);
    let before = state.read_with(cx, |s, _| s.clean.analyzed_at);
    clean_and_wait(cx, &state, rules);

    assert!(!cache(&home).join("app/a").exists() && !cache(&home).join("app/b").exists());
    assert!(
        cache(&home).join("other/o").exists(),
        "lo no elegido se conserva"
    );
    assert_eq!(*events.borrow(), 1);
    state.read_with(cx, |s, _| {
        assert_eq!(s.freed, 30);
        let result = s.clean.result.as_ref().unwrap();
        assert_eq!(result.outcome.size, 30);
        assert_eq!(result.mode, DeleteMode::Permanent);
        assert!(result.outcome.incidents.is_empty());
        assert_eq!(result.outcome.removed.len(), 2);
        assert!(s.clean.running.is_none());
        // Reanalizado: lo limpiado ya no aparece.
        let low = s
            .clean
            .analysis
            .iter()
            .flatten()
            .find(|a| a.rule.id == "low");
        assert!(low.is_none_or(|a| a.units.is_empty()));
        assert!(s.clean.analyzed_at >= before);
    });
}

#[gpui_kit::test]
fn dismissing_the_result_clears_it(cx: &mut TestAppContext) {
    let home = home();
    let state = new_state(cx, &home);
    analyze_and_wait(cx, &state);
    let rules = pick(cx, &state, &["other"]);
    clean_and_wait(cx, &state, rules);
    state.update(cx, |s, cx| s.dismiss_clean_result(cx));
    state.read_with(cx, |s, _| assert!(s.clean.result.is_none()));
}

#[gpui_kit::test]
fn cleaning_nothing_does_not_start(cx: &mut TestAppContext) {
    let home = home();
    let state = new_state(cx, &home);
    analyze_and_wait(cx, &state);
    state.update(cx, |s, cx| s.clean(Vec::new(), DeleteMode::Permanent, cx));
    state.read_with(cx, |s, _| {
        assert!(s.clean.running.is_none() && s.clean.result.is_none());
    });
}

#[gpui_kit::test]
fn clean_is_ignored_while_scanning(cx: &mut TestAppContext) {
    let home = home();
    let state = new_state(cx, &home);
    analyze_and_wait(cx, &state);
    let rules = pick(cx, &state, &["low"]);
    let root = home.path().to_owned();
    state.update(cx, |s, cx| {
        s.start_scan(root, cx);
        assert!(!s.can_clean());
        s.clean(rules, DeleteMode::Permanent, cx);
        assert!(s.clean.running.is_none());
    });
    wait_until(cx, &state, |s| !s.is_scanning());
    assert!(cache(&home).join("app/a").exists());
    state.read_with(cx, |s, _| assert!(s.clean.result.is_none()));
}

#[gpui_kit::test]
fn scan_and_analysis_are_ignored_while_cleaning(cx: &mut TestAppContext) {
    let home = home();
    let state = new_state(cx, &home);
    analyze_and_wait(cx, &state);
    let rules = pick(cx, &state, &["low"]);
    let root = home.path().to_owned();
    state.update(cx, |s, cx| {
        s.clean(rules, DeleteMode::Permanent, cx);
        assert!(s.clean.running.is_some());
        s.start_scan(root, cx);
        assert!(s.scan.is_none(), "no se escanea mientras se limpia");
        s.analyze(cx);
        assert!(s.clean.analyzing.is_none());
        assert!(!s.can_clean() && !s.can_delete());
    });
    wait_until(cx, &state, |s| {
        s.clean.running.is_none() && s.clean.analyzing.is_none()
    });
}

#[gpui_kit::test]
fn cleaned_paths_disappear_from_the_scanned_tree(cx: &mut TestAppContext) {
    let home = home();
    let state = new_state(cx, &home);
    analyze_and_wait(cx, &state);
    let root = home.path().to_owned();
    state.update(cx, |s, cx| s.start_scan(root, cx));
    wait_until(cx, &state, |s| {
        s.scan.as_ref().is_some_and(|s| !s.is_running())
    });
    let victim = cache(&home).join("app/b");
    let size_of_root = |cx: &mut TestAppContext| {
        state.read_with(cx, |s, _| {
            let tree = s.scan.as_ref().unwrap().tree.read();
            (
                tree.find(&victim).is_some(),
                tree.node(midiskscope_scanner::NodeId::ROOT).size,
            )
        })
    };
    let (present, total) = size_of_root(cx);
    assert!(present);
    let rules = pick(cx, &state, &["low"]);
    let revision = state.read_with(cx, |s, _| s.revision());
    clean_and_wait(cx, &state, rules);
    let (present, after) = size_of_root(cx);
    assert!(!present);
    assert_eq!(total - after, 30);
    assert!(state.read_with(cx, |s, _| s.revision()) > revision);
}

#[gpui_kit::test]
fn elevation_is_always_denied_in_tests(cx: &mut TestAppContext) {
    let home = home();
    let state = new_state(cx, &home);
    analyze_and_wait(cx, &state);
    let rules = pick(cx, &state, &["apt", "low"]);
    clean_and_wait(cx, &state, rules);
    assert!(home.path().join("apt/p.deb").exists());
    state.read_with(cx, |s, _| {
        let outcome = &s.clean.result.as_ref().unwrap().outcome;
        let apt: Vec<_> = outcome
            .incidents
            .iter()
            .filter(|i| i.rule == "apt")
            .collect();
        assert_eq!(apt.len(), 1);
        assert_eq!(apt[0].reason, Reason::PermissionDenied);
        assert!(outcome.incidents.iter().all(|i| i.rule == "apt"));
        assert_eq!(outcome.size, 30);
    });
}

#[gpui_kit::test]
fn cancel_task_stops_a_running_analysis(cx: &mut TestAppContext) {
    let home = home();
    let state = new_state(cx, &home);
    state.update(cx, |s, cx| {
        s.analyze(cx);
        assert!(s.clean.analyzing.is_some());
        s.cancel_task();
    });
    wait_until(cx, &state, |s| s.clean.analyzing.is_none());
    state.read_with(cx, |s, _| {
        assert!(
            s.clean.analysis.is_none(),
            "un análisis cancelado se descarta"
        );
    });
}
