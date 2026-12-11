//! Textos de la interfaz desde `locales/*.ftl` (DISENO.md §9).

use fluent_bundle::{FluentArgs, FluentBundle, FluentResource, FluentValue};
use gpui_kit::{App, Global, SharedString};
use unic_langid::{langid, LanguageIdentifier};

const ES: &str = include_str!("../locales/es.ftl");
const EN: &str = include_str!("../locales/en.ftl");

/// Marca del idioma para los formatos de números y fechas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Spanish,
    English,
}

struct Texts(FluentBundle<FluentResource>);

impl Global for Texts {}

impl Texts {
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

/// Idioma del sistema; si no es español ni inglés, español.
pub fn init(cx: &mut App) {
    let is_english = sys_locale::get_locale().is_some_and(|l| l.to_lowercase().starts_with("en"));
    cx.set_global(if is_english {
        Texts::new(langid!("en"), EN)
    } else {
        Texts::new(langid!("es"), ES)
    });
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
    cx.set_global(match language {
        Language::English => Texts::new(langid!("en"), EN),
        Language::Spanish => Texts::new(langid!("es"), ES),
    });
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
