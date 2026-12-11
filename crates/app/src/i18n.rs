//! Textos de la interfaz desde `locales/*.ftl` (DISENO.md §9).

use fluent_bundle::{FluentBundle, FluentResource};
use gpui_kit::{App, Global, SharedString};
use unic_langid::{langid, LanguageIdentifier};

const ES: &str = include_str!("../locales/es.ftl");
const EN: &str = include_str!("../locales/en.ftl");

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
        let pattern = self.0.get_message(key)?.value()?;
        Some(
            self.0
                .format_pattern(pattern, None, &mut Vec::new())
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
}
