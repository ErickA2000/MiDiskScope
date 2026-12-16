//! Cambio de idioma en caliente y su guardado en los ajustes (sin tocar la configuración real).

use gpui_kit::component::input::InputState;
use gpui_kit::{
    div, AppContext as _, Context, Entity, IntoElement, Render, Subscription, TestAppContext,
    Window,
};
use tempfile::TempDir;

use super::*;

fn open(cx: &mut TestAppContext) -> (TempDir, std::path::PathBuf) {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("settings.json");
    cx.update(crate::init);
    cx.update(|cx| crate::settings::init_with_file(file.clone(), cx));
    (dir, file)
}

#[test]
fn explicit_preferences_resolve_to_their_language() {
    assert_eq!(LanguagePreference::Spanish.resolve(), Language::Spanish);
    assert_eq!(LanguagePreference::English.resolve(), Language::English);
}

#[test]
fn every_preference_has_a_label_in_both_languages() {
    let es = Texts::new(Language::Spanish, ES);
    let en = Texts::new(Language::English, EN);
    for preference in LanguagePreference::ALL {
        assert!(es.get(preference.label_key()).is_some());
        assert!(en.get(preference.label_key()).is_some());
    }
}

#[gpui_kit::test]
fn set_changes_the_language_of_t_immediately(cx: &mut TestAppContext) {
    let _dir = open(cx);
    cx.update(|cx| {
        LanguagePreference::English.set(cx);
        let english = t("settings-language", cx);
        assert_eq!(language(cx), Language::English);
        LanguagePreference::Spanish.set(cx);
        let spanish = t("settings-language", cx);
        assert_eq!(language(cx), Language::Spanish);
        assert_ne!(english, spanish);
    });
}

#[gpui_kit::test]
fn set_saves_the_preference_in_the_settings_file(cx: &mut TestAppContext) {
    let (_dir, file) = open(cx);
    cx.update(|cx| {
        LanguagePreference::English.set(cx);
        assert_eq!(LanguagePreference::current(cx), LanguagePreference::English);
    });
    assert_eq!(Settings::load(&file).language, LanguagePreference::English);
}

#[gpui_kit::test]
fn init_uses_the_saved_language(cx: &mut TestAppContext) {
    let (_dir, file) = open(cx);
    cx.update(|cx| LanguagePreference::English.set(cx));
    assert_eq!(Settings::load(&file).language, LanguagePreference::English);
    cx.update(|cx| {
        crate::settings::init_with_file(file.clone(), cx);
        init(cx);
        assert_eq!(language(cx), Language::English);
    });
}

struct Probe {
    search: Entity<InputState>,
    _placeholder: Subscription,
}

impl Probe {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let text = t("explore-search", cx);
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(text));
        let subscription = localized_placeholder(&search, "explore-search", window, cx);
        Self {
            search,
            _placeholder: subscription,
        }
    }
}

impl Render for Probe {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

#[gpui_kit::test]
fn search_placeholder_follows_the_language(cx: &mut TestAppContext) {
    let _dir = open(cx);
    cx.update(|cx| LanguagePreference::Spanish.set(cx));
    let (probe, cx) = cx.add_window_view(Probe::new);
    let placeholder = |probe: &Entity<Probe>, cx: &mut gpui_kit::VisualTestContext| {
        probe.read_with(cx, |probe, cx| {
            probe.search.read(cx).presentation().placeholder().clone()
        })
    };
    let spanish = cx.update(|_, cx| t("explore-search", cx));
    assert_eq!(placeholder(&probe, cx), spanish);

    cx.update(|_, cx| LanguagePreference::English.set(cx));
    cx.run_until_parked();
    let english = cx.update(|_, cx| t("explore-search", cx));
    assert_ne!(english, spanish);
    assert_eq!(placeholder(&probe, cx), english);
}
