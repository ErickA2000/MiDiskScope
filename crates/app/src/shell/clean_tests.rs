//! Atajos y navegación hacia Limpieza. Las reglas son propias y apuntan a un `TempDir`.

use std::fs;

use gpui_kit::{px, Entity, TestAppContext, VisualTestContext};
use midiskscope_cleaner::{Places, Rule};
use tempfile::TempDir;

use super::*;
use crate::state::CleanState;

const RULES: &str = r#"
[[rule]]
id = "thumbnails"
risk = "low"
selected = true
[[rule.target]]
path = "{cache}/thumbnails"
"#;

fn open(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
    cx.update(crate::init);
    cx.executor().allow_parking();
    let (shell, cx) = cx.add_window_view(Shell::new);
    cx.simulate_resize(gpui_kit::size(px(1280.), px(800.)));
    (shell, cx)
}

fn state_of(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Entity<AppState> {
    shell.read_with(cx, |shell, _| shell.state.clone())
}

fn wait_analysis(state: &Entity<AppState>, cx: &mut VisualTestContext) {
    for _ in 0..10_000 {
        cx.run_until_parked();
        let done = state.read_with(cx, |s, _| {
            s.clean.analyzing.is_none() && s.clean.analysis.is_some()
        });
        if done {
            return;
        }
        std::thread::yield_now();
    }
    panic!("el análisis no terminó");
}

fn with_rules(state: &Entity<AppState>, cx: &mut VisualTestContext) -> TempDir {
    let home = TempDir::new().unwrap();
    fs::create_dir_all(home.path().join(".cache/thumbnails")).unwrap();
    fs::write(home.path().join(".cache/thumbnails/a.png"), vec![b'x'; 500]).unwrap();
    let (rules, places) = (Rule::parse(RULES).unwrap(), Places::for_home(home.path()));
    state.update(cx, |s, _| s.clean = CleanState::for_test(rules, places));
    home
}

#[gpui_kit::test]
fn ctrl_3_opens_clean_and_analyzes(cx: &mut TestAppContext) {
    let (shell, cx) = open(cx);
    let state = state_of(&shell, cx);
    let home = with_rules(&state, cx);
    state.read_with(cx, |s, _| assert!(s.clean.analysis.is_none()));

    cx.simulate_keystrokes("ctrl-3");
    assert_eq!(shell.read_with(cx, |s, _| s.active), View::Clean);
    wait_analysis(&state, cx);
    cx.simulate_resize(gpui_kit::size(px(1100.), px(700.)));
    state.read_with(cx, |s, _| {
        assert_eq!(s.clean.total_size(), Some(500));
        assert_eq!(s.clean.selected().len(), 1);
    });
    assert!(
        home.path().join(".cache/thumbnails/a.png").exists(),
        "analizar no borra"
    );
}

#[gpui_kit::test]
fn returning_to_clean_does_not_analyze_again(cx: &mut TestAppContext) {
    let (shell, cx) = open(cx);
    let state = state_of(&shell, cx);
    let _home = with_rules(&state, cx);
    cx.simulate_keystrokes("ctrl-3");
    wait_analysis(&state, cx);
    let at = state.read_with(cx, |s, _| s.clean.analyzed_at);
    cx.simulate_keystrokes("ctrl-1 ctrl-3");
    cx.run_until_parked();
    state.read_with(cx, |s, _| {
        assert!(s.clean.analyzing.is_none());
        assert_eq!(s.clean.analyzed_at, at);
    });
}

#[gpui_kit::test]
fn ctrl_r_in_clean_analyzes_again_without_scanning(cx: &mut TestAppContext) {
    let (shell, cx) = open(cx);
    let state = state_of(&shell, cx);
    let _home = with_rules(&state, cx);
    cx.simulate_keystrokes("ctrl-3");
    wait_analysis(&state, cx);
    let before = state.read_with(cx, |s, _| s.clean.analyzed_at);
    cx.simulate_keystrokes("ctrl-r");
    wait_analysis(&state, cx);
    state.read_with(cx, |s, _| {
        assert!(s.scan.is_none());
        assert!(s.clean.analyzed_at > before, "se analizó otra vez");
    });
}

#[gpui_kit::test]
fn escape_cancels_a_running_analysis(cx: &mut TestAppContext) {
    let (shell, cx) = open(cx);
    let state = state_of(&shell, cx);
    let _home = with_rules(&state, cx);
    cx.simulate_keystrokes("ctrl-3 escape");
    wait_analysis_or_cancelled(&state, cx);
    assert_eq!(shell.read_with(cx, |s, _| s.active), View::Clean);
}

fn wait_analysis_or_cancelled(state: &Entity<AppState>, cx: &mut VisualTestContext) {
    for _ in 0..10_000 {
        cx.run_until_parked();
        if state.read_with(cx, |s, _| s.clean.analyzing.is_none()) {
            return;
        }
        std::thread::yield_now();
    }
    panic!("el análisis no terminó");
}
