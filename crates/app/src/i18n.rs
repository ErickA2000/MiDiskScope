//! Textos de la interfaz desde `locales/*.ftl` (DISENO.md §9).

use gpui_kit::component::input::InputState;
use gpui_kit::{App, Context, Entity, Global, SharedString, Subscription, Window};
use midiskscope_i18n::{Catalog, FluentArgs, FluentValue};
pub use midiskscope_i18n::{Language, LanguagePreference};

use crate::settings::Settings;

const ES: &str = include_str!("../locales/es.ftl");
const EN: &str = include_str!("../locales/en.ftl");

/// Lo que la preferencia de idioma hace en la app: leerla de los ajustes y cambiarla.
pub trait LanguagePreferenceExt {
    fn current(cx: &App) -> LanguagePreference;
    fn set(self, cx: &mut App);
}

impl LanguagePreferenceExt for LanguagePreference {
    fn current(cx: &App) -> LanguagePreference {
        Settings::get(cx).language
    }

    /// Guarda la preferencia y cambia los textos de todas las ventanas.
    fn set(self, cx: &mut App) {
        Settings::update(cx, |settings| settings.language = self);
        cx.set_global(Texts::for_language(self.resolve()));
        cx.refresh_windows();
    }
}

/// Textos del idioma activo. Las vistas que guardan algún texto (como el de ayuda de un campo)
/// lo observan para actualizarlo al cambiar de idioma.
pub struct Texts(Catalog);

impl Global for Texts {}

impl Texts {
    fn for_language(language: Language) -> Self {
        match language {
            Language::English => Texts::new(Language::English, EN),
            Language::Spanish => Texts::new(Language::Spanish, ES),
        }
    }

    fn new(language: Language, source: &str) -> Self {
        Self(Catalog::new(language, source))
    }

    fn get(&self, key: &str) -> Option<String> {
        self.0.get(key)
    }

    fn format(&self, key: &str, args: Option<&FluentArgs>) -> Option<String> {
        self.0.format(key, args)
    }
}

/// Idioma de los ajustes (por defecto, el del sistema).
pub fn init(cx: &mut App) {
    let language = LanguagePreference::current(cx).resolve();
    cx.set_global(Texts::for_language(language));
}

/// Texto de `key` en el idioma activo; si falta, devuelve la propia clave.
pub fn t(key: &str, cx: &App) -> SharedString {
    cx.global::<Texts>()
        .get(key)
        .unwrap_or_else(|| key.to_owned())
        .into()
}

/// Texto de `key` con sus variables. Los números que decidan un plural van como número;
/// los que se muestran, ya formateados.
pub fn tr<const N: usize>(
    key: &str,
    args: [(&'static str, FluentValue<'static>); N],
    cx: &App,
) -> SharedString {
    let args = FluentArgs::from_iter(args);
    cx.global::<Texts>()
        .format(key, Some(&args))
        .unwrap_or_else(|| key.to_owned())
        .into()
}

/// Mantiene el texto de ayuda de `input` en el idioma activo.
pub fn localized_placeholder<V: 'static>(
    input: &Entity<InputState>,
    key: &'static str,
    window: &mut Window,
    cx: &mut Context<V>,
) -> Subscription {
    let input = input.downgrade();
    cx.observe_global_in::<Texts>(window, move |_, window, cx| {
        let text = t(key, cx);
        if let Some(input) = input.upgrade() {
            input.update(cx, |state, cx| state.set_placeholder(text, window, cx));
        }
    })
}

pub fn language(cx: &App) -> Language {
    cx.global::<Texts>().0.language()
}

/// Fuerza el idioma en los tests, que no deben depender del sistema.
#[cfg(test)]
pub fn set_language(language: Language, cx: &mut App) {
    cx.set_global(Texts::for_language(language));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::View;

    #[test]
    fn both_languages_define_the_same_valid_keys() {
        assert_eq!(
            midiskscope_i18n::check_sources(ES, EN),
            Vec::<String>::new()
        );
    }

    #[test]
    fn every_view_has_a_title() {
        let es = Texts::new(Language::Spanish, ES);
        for view in View::ALL {
            assert!(es.get(view.title_key()).is_some());
        }
    }

    #[test]
    fn every_bundled_rule_has_a_name_and_description_in_both_languages() {
        let es = Texts::new(Language::Spanish, ES);
        let en = Texts::new(Language::English, EN);
        let rules = midiskscope_cleaner::linux_rules()
            .into_iter()
            .chain(midiskscope_cleaner::windows_rules());
        for rule in rules {
            for key in [
                format!("rule-{}", rule.id),
                format!("rule-{}-desc", rule.id),
            ] {
                assert!(es.get(&key).is_some(), "falta {key} en es.ftl");
                assert!(en.get(&key).is_some(), "falta {key} en en.ftl");
            }
        }
    }
}

#[cfg(test)]
mod preference_tests;
