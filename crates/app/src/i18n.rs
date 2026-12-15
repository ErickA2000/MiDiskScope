//! Textos de la interfaz desde `locales/*.ftl` (DISENO.md §9).

use fluent_bundle::{FluentArgs, FluentBundle, FluentResource, FluentValue};
use gpui_kit::component::input::InputState;
use gpui_kit::{App, Context, Entity, Global, SharedString, Subscription, Window};
use serde::{Deserialize, Serialize};
use unic_langid::{langid, LanguageIdentifier};

use crate::settings::Settings;

const ES: &str = include_str!("../locales/es.ftl");
const EN: &str = include_str!("../locales/en.ftl");

/// Marca del idioma para los formatos de números y fechas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Spanish,
    English,
}

/// Idioma elegido en Ajustes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LanguagePreference {
    #[default]
    System,
    Spanish,
    English,
}

impl LanguagePreference {
    pub const ALL: [Self; 3] = [Self::System, Self::Spanish, Self::English];

    pub fn label_key(self) -> &'static str {
        match self {
            Self::System => "language-system",
            Self::Spanish => "language-es",
            Self::English => "language-en",
        }
    }

    /// Idioma que resulta: el del sistema si no se eligió otro; si no es español ni inglés,
    /// español.
    pub fn resolve(self) -> Language {
        match self {
            Self::Spanish => Language::Spanish,
            Self::English => Language::English,
            Self::System => {
                let locale = sys_locale::get_locale().unwrap_or_default();
                if locale.to_lowercase().starts_with("en") {
                    Language::English
                } else {
                    Language::Spanish
                }
            }
        }
    }

    pub fn current(cx: &App) -> Self {
        Settings::get(cx).language
    }

    /// Guarda la preferencia y cambia los textos de todas las ventanas.
    pub fn set(self, cx: &mut App) {
        Settings::update(cx, |settings| settings.language = self);
        cx.set_global(Texts::for_language(self.resolve()));
        cx.refresh_windows();
    }
}

/// Textos del idioma activo. Las vistas que guardan algún texto (como el de ayuda de un campo)
/// lo observan para actualizarlo al cambiar de idioma.
pub struct Texts(FluentBundle<FluentResource>);

impl Global for Texts {}

impl Texts {
    fn for_language(language: Language) -> Self {
        match language {
            Language::English => Texts::new(langid!("en"), EN),
            Language::Spanish => Texts::new(langid!("es"), ES),
        }
    }

    fn new(language: LanguageIdentifier, source: &str) -> Self {
        // Los .ftl van embebidos: un fallo aquí es de programación y lo detecta el test.
        let resource = FluentResource::try_new(source.to_owned()).expect("archivo .ftl no válido");
        let mut bundle = FluentBundle::new(vec![language]);
        bundle.set_use_isolating(false);
        bundle.add_resource(resource).expect("clave .ftl repetida");
        Self(bundle)
    }

    fn get(&self, key: &str) -> Option<String> {
        self.format(key, None)
    }

    fn format(&self, key: &str, args: Option<&FluentArgs>) -> Option<String> {
        let pattern = self.0.get_message(key)?.value()?;
        Some(
            self.0
                .format_pattern(pattern, args, &mut Vec::new())
                .into_owned(),
        )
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
    let locales = &cx.global::<Texts>().0.locales;
    if locales.iter().any(|l| l.language.as_str() == "en") {
        Language::English
    } else {
        Language::Spanish
    }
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

    fn keys(source: &str) -> Vec<&str> {
        source
            .lines()
            .filter_map(|line| line.split_once(" = ").map(|(key, _)| key))
            .collect()
    }

    #[test]
    fn both_languages_define_the_same_valid_keys() {
        assert_eq!(keys(ES), keys(EN));
        let (es, en) = (Texts::new(langid!("es"), ES), Texts::new(langid!("en"), EN));
        for key in keys(ES) {
            assert!(es.get(key).is_some(), "falta {key} en es.ftl");
            assert!(en.get(key).is_some(), "falta {key} en en.ftl");
        }
    }

    #[test]
    fn every_view_has_a_title() {
        let es = Texts::new(langid!("es"), ES);
        for view in View::ALL {
            assert!(es.get(view.title_key()).is_some());
        }
    }

    #[test]
    fn every_bundled_rule_has_a_name_and_description_in_both_languages() {
        let es = Texts::new(langid!("es"), ES);
        let en = Texts::new(langid!("en"), EN);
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
