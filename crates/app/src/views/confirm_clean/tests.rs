//! Diálogo de confirmación de la limpieza. Los diálogos necesitan `Root`. Solo se confirma en
//! modo permanente sobre un `TempDir`: la papelera real nunca se toca.

use std::fs;
use std::path::Path;

use gpui_kit::component::Root;
use gpui_kit::{px, Entity, TestAppContext, VisualTestContext};
use midiskscope_cleaner::{Places, Rule};
use tempfile::TempDir;

use super::*;
use crate::state::CleanState;
use crate::views::CleanView;

const RULES: &str = r#"
[[rule]]
id = "low"
risk = "low"
selected = true
[[rule.target]]
path = "{cache}/app"

[[rule]]
id = "high"
risk = "high"
[[rule.target]]
path = "{cache}/risky"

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

struct Env {
    home: TempDir,
    state: Entity<AppState>,
    rules: Vec<Arc<RuleAnalysis>>,
}

impl Env {
    fn rule(&self, id: &str) -> Arc<RuleAnalysis> {
        self.rules.iter().find(|a| a.rule.id == id).unwrap().clone()
    }
}

fn open(cx: &mut TestAppContext) -> (Env, &mut VisualTestContext) {
    cx.update(crate::init);
    cx.executor().allow_parking();
    let home = TempDir::new().unwrap();
    write(home.path().join(".cache/app/a"), 10);
    write(home.path().join(".cache/risky/r"), 7);
    write(home.path().join("apt/p.deb"), 100);
    let state = cx.new(AppState::new);
    let rules = Rule::parse(RULES).unwrap();
    let places = Places::for_home(home.path());
    state.update(cx, |s, _| s.clean = CleanState::for_test(rules, places));
    let host = state.clone();
    let (_, vcx) = cx.add_window_view(move |window, cx| {
        let view = cx.new(|cx| CleanView::new(host, cx));
        Root::new(view, window, cx)
    });
    vcx.simulate_resize(gpui_kit::size(px(1100.), px(700.)));
    state.update(vcx, |s, cx| s.analyze(cx));
    for _ in 0..10_000 {
        vcx.run_until_parked();
        if state.read_with(vcx, |s, _| s.clean.analysis.is_some()) {
            break;
        }
        std::thread::yield_now();
    }
    let rules = state.read_with(vcx, |s, _| s.clean.analysis.clone().unwrap());
    (Env { home, state, rules }, vcx)
}

fn dialog(env: &Env, ids: &[&str], cx: &mut VisualTestContext) -> Entity<ConfirmClean> {
    let rules: Vec<_> = ids.iter().map(|id| env.rule(id)).collect();
    let state = env.state.clone();
    cx.update(|window, cx| {
        let focus = cx.focus_handle();
        cx.new(|cx| ConfirmClean::new(state, rules, focus, window, cx))
    })
}

fn type_word(dialog: &Entity<ConfirmClean>, word: &str, cx: &mut VisualTestContext) {
    let word = word.to_owned();
    cx.update(|window, cx| {
        let input = dialog.read(cx).word.clone();
        input.update(cx, |input, cx| input.set_value(word, window, cx));
    });
}

fn can_confirm(dialog: &Entity<ConfirmClean>, cx: &mut VisualTestContext) -> bool {
    dialog.read_with(cx, |d, cx| d.can_confirm(cx))
}

fn wait_cleaned(env: &Env, cx: &mut VisualTestContext) {
    for _ in 0..10_000 {
        cx.run_until_parked();
        let done = env.state.read_with(cx, |s, _| {
            s.clean.running.is_none() && s.clean.result.is_some() && s.clean.analyzing.is_none()
        });
        if done {
            return;
        }
        std::thread::yield_now();
    }
    panic!("la limpieza no terminó");
}

#[gpui_kit::test]
fn the_dialog_opens_in_trash_mode(cx: &mut TestAppContext) {
    let (env, cx) = open(cx);
    let d = dialog(&env, &["low"], cx);
    d.read_with(cx, |d, _| {
        assert_eq!(d.mode, DeleteMode::ToTrash);
        assert_eq!(d.plan.items.len(), 1);
        assert_eq!(d.plan.total_size(), 10);
        assert!(!d.needs_word());
    });
    assert!(can_confirm(&d, cx));
}

#[gpui_kit::test]
fn the_permanent_checkbox_switches_mode_and_adds_admin_rules(cx: &mut TestAppContext) {
    let (env, cx) = open(cx);
    let d = dialog(&env, &["low", "apt"], cx);
    d.read_with(cx, |d, _| {
        assert_eq!(d.admin_rules().count(), 0, "con la papelera, sin permisos");
        assert_eq!(d.total(), 10);
        assert_eq!(d.rules.len() - d.active().count(), 1);
    });
    d.update(cx, |d, cx| d.set_mode(DeleteMode::Permanent, cx));
    d.read_with(cx, |d, _| {
        assert_eq!(d.mode, DeleteMode::Permanent);
        assert_eq!(d.admin_rules().count(), 1);
        assert_eq!(d.total(), 110);
        assert_eq!(d.plan.items.len(), 1, "el plan no incluye lo del auxiliar");
    });
    d.update(cx, |d, cx| d.set_mode(DeleteMode::ToTrash, cx));
    d.read_with(cx, |d, _| assert_eq!(d.total(), 10));
}

#[gpui_kit::test]
fn only_permanent_only_rules_cannot_be_confirmed_with_the_trash(cx: &mut TestAppContext) {
    let (env, cx) = open(cx);
    let d = dialog(&env, &["apt"], cx);
    assert!(!can_confirm(&d, cx));
    d.update(cx, |d, cx| d.set_mode(DeleteMode::Permanent, cx));
    assert!(can_confirm(&d, cx));
}

#[gpui_kit::test]
fn a_high_risk_rule_requires_typing_the_word(cx: &mut TestAppContext) {
    let (env, cx) = open(cx);
    let d = dialog(&env, &["low", "high"], cx);
    d.read_with(cx, |d, _| assert!(d.needs_word()));
    assert!(!can_confirm(&d, cx));
    type_word(&d, "delete", cx);
    assert!(!can_confirm(&d, cx), "distingue mayúsculas");
    type_word(&d, "DEL", cx);
    assert!(!can_confirm(&d, cx));
    let word = cx.update(|_, cx| t("confirm-word", cx).to_string());
    type_word(&d, &word, cx);
    assert!(can_confirm(&d, cx));
    type_word(&d, "", cx);
    assert!(!can_confirm(&d, cx));
}

#[gpui_kit::test]
fn confirm_without_the_word_does_nothing(cx: &mut TestAppContext) {
    let (env, cx) = open(cx);
    let d = dialog(&env, &["high"], cx);
    d.update(cx, |d, cx| d.set_mode(DeleteMode::Permanent, cx));
    cx.update(|window, cx| d.update(cx, |d, cx| d.confirm(window, cx)));
    cx.run_until_parked();
    env.state.read_with(cx, |s, _| {
        assert!(s.clean.running.is_none() && s.clean.result.is_none());
    });
    assert!(env.home.path().join(".cache/risky/r").exists());
}

#[gpui_kit::test]
fn confirming_in_permanent_mode_cleans_the_selected_rules(cx: &mut TestAppContext) {
    let (env, cx) = open(cx);
    let d = dialog(&env, &["low"], cx);
    d.update(cx, |d, cx| d.set_mode(DeleteMode::Permanent, cx));
    cx.update(|window, cx| d.update(cx, |d, cx| d.confirm(window, cx)));
    wait_cleaned(&env, cx);
    assert!(!env.home.path().join(".cache/app/a").exists());
    assert!(env.home.path().join(".cache/risky/r").exists());
    env.state.read_with(cx, |s, _| {
        let result = s.clean.result.as_ref().unwrap();
        assert_eq!(
            (result.mode, result.outcome.size),
            (DeleteMode::Permanent, 10)
        );
    });
}

#[gpui_kit::test]
fn enter_does_not_confirm_the_dialog(cx: &mut TestAppContext) {
    let (env, cx) = open(cx);
    // Si Intro confirmara, esto limpiaría; sin archivos no se mueve nada a la papelera.
    fs::remove_file(env.home.path().join(".cache/app/a")).unwrap();
    let rules = vec![env.rule("low")];
    let state = env.state.clone();
    cx.update(|window, cx| confirm_clean(state, rules, window, cx));
    cx.run_until_parked();
    assert!(cx.update(|window, cx| window.has_active_dialog(cx)));

    // Con el foco fuera de «Cancelar», Intro lanza la acción de aceptar del diálogo.
    cx.update(|window, cx| window.blur(cx));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(
        cx.update(|window, cx| window.has_active_dialog(cx)),
        "sigue abierto"
    );
    env.state.read_with(cx, |s, _| {
        assert!(s.clean.running.is_none() && s.clean.result.is_none());
    });
}

#[gpui_kit::test]
fn the_dialog_renders_with_every_kind_of_rule_and_mode(cx: &mut TestAppContext) {
    let (env, cx) = open(cx);
    let state = env.state.clone();
    let rules = env.rules.clone();
    cx.update(|window, cx| confirm_clean(state, rules, window, cx));
    cx.simulate_resize(gpui_kit::size(px(1000.), px(700.)));
    cx.run_until_parked();
    assert!(cx.update(|window, cx| window.has_active_dialog(cx)));
}

#[gpui_kit::test]
fn the_dialog_opens_in_permanent_mode_when_the_setting_says_so(cx: &mut TestAppContext) {
    let (env, cx) = open(cx);
    cx.update(|_, cx| {
        crate::settings::Settings::update(cx, |s| {
            s.delete_mode = crate::settings::DeletePreference::Permanent
        })
    });
    let d = dialog(&env, &["low", "apt"], cx);
    d.read_with(cx, |d, _| {
        assert_eq!(d.mode, DeleteMode::Permanent);
        assert_eq!(d.admin_rules().count(), 1, "el plan ya es el permanente");
    });
}

#[gpui_kit::test]
fn the_dialog_opens_in_trash_mode_when_the_setting_says_trash(cx: &mut TestAppContext) {
    let (env, cx) = open(cx);
    cx.update(|_, cx| {
        crate::settings::Settings::update(cx, |s| {
            s.delete_mode = crate::settings::DeletePreference::Trash
        })
    });
    let d = dialog(&env, &["low"], cx);
    d.read_with(cx, |d, _| assert_eq!(d.mode, DeleteMode::ToTrash));
}
