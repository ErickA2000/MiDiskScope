//! La vista Limpieza se pinta con datos, con resultado, vacía y con reglas expandidas.
//! Solo se usan reglas propias sobre un `TempDir`.

use std::fs;

use gpui_kit::{px, AppContext as _, Entity, TestAppContext, VisualTestContext};
use midiskscope_cleaner::{DeleteMode, Places, Reason, Rule};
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

[[rule]]
id = "trash"
kind = "trash"
risk = "medium"
[[rule.target]]
path = "{data}/Trash/files"

[[rule]]
id = "core-dumps"
risk = "high"
admin = "core-dumps"
[[rule.target]]
path = "{home}/dumps"
"#;

fn open(
    cx: &mut TestAppContext,
) -> (
    TempDir,
    Entity<CleanView>,
    Entity<AppState>,
    &mut VisualTestContext,
) {
    cx.update(crate::init);
    cx.executor().allow_parking();
    let home = TempDir::new().unwrap();
    fs::create_dir_all(home.path().join(".cache/thumbnails/big")).unwrap();
    fs::write(
        home.path().join(".cache/thumbnails/big/a.png"),
        vec![b'x'; 2048],
    )
    .unwrap();
    fs::create_dir_all(home.path().join(".local/share/Trash/files")).unwrap();
    fs::write(home.path().join(".local/share/Trash/files/t"), b"x").unwrap();
    fs::create_dir_all(home.path().join("dumps")).unwrap();
    fs::write(home.path().join("dumps/core"), vec![b'x'; 4096]).unwrap();
    let state = cx.new(AppState::new);
    let (rules, places) = (Rule::parse(RULES).unwrap(), Places::for_home(home.path()));
    state.update(cx, |s, _| s.clean = CleanState::for_test(rules, places));
    let host = state.clone();
    let (view, vcx) = cx.add_window_view(move |_, cx| CleanView::new(host, cx));
    vcx.simulate_resize(gpui_kit::size(px(1200.), px(800.)));
    (home, view, state, vcx)
}

fn analyze(state: &Entity<AppState>, cx: &mut VisualTestContext) {
    state.update(cx, |s, cx| s.analyze(cx));
    for _ in 0..10_000 {
        cx.run_until_parked();
        if state.read_with(cx, |s, _| s.clean.analysis.is_some()) {
            return;
        }
        std::thread::yield_now();
    }
    panic!("el análisis no terminó");
}

#[gpui_kit::test]
fn it_renders_empty_before_the_first_analysis(cx: &mut TestAppContext) {
    let (_home, _view, state, cx) = open(cx);
    cx.simulate_resize(gpui_kit::size(px(960.), px(600.)));
    state.read_with(cx, |s, _| assert!(s.clean.analysis.is_none()));
}

#[gpui_kit::test]
fn it_renders_while_analyzing(cx: &mut TestAppContext) {
    let (_home, _view, state, cx) = open(cx);
    state.update(cx, |s, cx| s.analyze(cx));
    assert!(state.read_with(cx, |s, _| s.clean.analyzing.is_some()));
    cx.simulate_resize(gpui_kit::size(px(1000.), px(700.)));
    analyze(&state, cx);
}

#[gpui_kit::test]
fn it_renders_an_analysis_with_no_rules_found(cx: &mut TestAppContext) {
    let (_home, _view, state, cx) = open(cx);
    state.update(cx, |s, _| {
        s.clean = CleanState::for_test(Vec::new(), Places::default());
    });
    analyze(&state, cx);
    cx.simulate_resize(gpui_kit::size(px(1000.), px(700.)));
    state.read_with(cx, |s, _| {
        assert!(s.clean.analysis.as_ref().unwrap().is_empty())
    });
}

#[gpui_kit::test]
fn it_renders_the_rules_and_toggles_the_expanded_detail(cx: &mut TestAppContext) {
    let (_home, view, state, cx) = open(cx);
    analyze(&state, cx);
    cx.simulate_resize(gpui_kit::size(px(1100.), px(750.)));
    assert_eq!(
        state.read_with(cx, |s, _| s.clean.analysis.as_ref().unwrap().len()),
        3
    );

    view.update(cx, |v, cx| v.toggle_expanded("thumbnails", cx));
    assert!(view.read_with(cx, |v, _| v.expanded.contains("thumbnails")));
    cx.simulate_resize(gpui_kit::size(px(1000.), px(700.)));
    view.update(cx, |v, cx| {
        v.toggle_expanded("trash", cx);
        v.toggle_expanded("core-dumps", cx);
    });
    cx.simulate_resize(gpui_kit::size(px(1200.), px(800.)));
    view.update(cx, |v, cx| v.toggle_expanded("thumbnails", cx));
    view.read_with(cx, |v, _| {
        assert!(!v.expanded.contains("thumbnails"));
        assert_eq!(v.expanded.len(), 2);
    });
}

#[cfg(target_os = "linux")]
#[gpui_kit::test]
fn it_renders_the_result_of_a_real_cleanup_with_skipped_items(cx: &mut TestAppContext) {
    let (home, _view, state, cx) = open(cx);
    analyze(&state, cx);
    let held = fs::File::open(home.path().join(".cache/thumbnails/big/a.png")).unwrap();
    let rules = state.read_with(cx, |s, _| {
        let all = s.clean.analysis.iter().flatten();
        all.filter(|a| a.rule.id != "trash")
            .cloned()
            .collect::<Vec<_>>()
    });
    state.update(cx, |s, cx| s.clean(rules, DeleteMode::Permanent, cx));
    for _ in 0..10_000 {
        cx.run_until_parked();
        let done = state.read_with(cx, |s, _| {
            s.clean.running.is_none() && s.clean.result.is_some()
        });
        if done {
            break;
        }
        std::thread::yield_now();
    }
    drop(held);
    cx.simulate_resize(gpui_kit::size(px(1100.), px(800.)));
    state.read_with(cx, |s, _| {
        let outcome = &s.clean.result.as_ref().unwrap().outcome;
        // Un archivo abierto (se salta) y la regla de administrador denegada en los tests.
        assert_eq!(outcome.count(false), 2);
        assert!(outcome.incidents.iter().any(|i| i.reason == Reason::InUse));
        assert!(outcome
            .incidents
            .iter()
            .any(|i| i.reason == Reason::PermissionDenied));
    });
    assert!(home.path().join(".cache/thumbnails/big/a.png").exists());
    assert!(home.path().join("dumps/core").exists());
    state.update(cx, |s, cx| s.dismiss_clean_result(cx));
    cx.simulate_resize(gpui_kit::size(px(1000.), px(700.)));
}

#[gpui_kit::test]
fn the_summary_subtitle_shows_the_analysis_total(cx: &mut TestAppContext) {
    let (_home, view, state, cx) = open(cx);
    assert!(view.update(cx, |v, cx| v.subtitle(cx)).is_none());
    analyze(&state, cx);
    let subtitle = view.update(cx, |v, cx| v.subtitle(cx));
    assert!(subtitle.is_some_and(|s| !s.is_empty()));
}
