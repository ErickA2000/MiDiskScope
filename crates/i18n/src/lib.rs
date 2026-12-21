//! Idioma y textos de MiDiskScope con Fluent (DISENO.md §9), sin GPUI: los usan la app y la
//! CLI (MEJORAS C6). Cada una embebe sus propios `.ftl`; aquí solo está cómo se leen.

use fluent_bundle::{FluentBundle, FluentResource};
use serde::{Deserialize, Serialize};
use unic_langid::{langid, LanguageIdentifier};

pub use fluent_bundle::{FluentArgs, FluentValue};

/// Idioma de los textos y de los formatos de números y fechas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Spanish,
    English,
}

impl Language {
    fn id(self) -> LanguageIdentifier {
        match self {
            Self::Spanish => langid!("es"),
            Self::English => langid!("en"),
        }
    }

    /// El de un código como `en_US.UTF-8`, `en-GB` o `es`; si no es inglés, español.
    pub fn from_locale(locale: &str) -> Self {
        if locale.trim().to_lowercase().starts_with("en") {
            Self::English
        } else {
            Self::Spanish
        }
    }

    /// El del sistema; si no es español ni inglés, español.
    pub fn system() -> Self {
        Self::from_locale(&sys_locale::get_locale().unwrap_or_default())
    }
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

    /// Idioma que resulta: el del sistema si no se eligió otro.
    pub fn resolve(self) -> Language {
        match self {
            Self::Spanish => Language::Spanish,
            Self::English => Language::English,
            Self::System => Language::system(),
        }
    }

    /// La preferencia guardada en el `settings.json` de la app; la del sistema si no hay o
    /// no se entiende.
    pub fn from_settings_json(text: &str) -> Self {
        #[derive(Deserialize)]
        struct Saved {
            #[serde(default)]
            language: LanguagePreference,
        }
        serde_json::from_str::<Saved>(text).map_or(Self::System, |saved| saved.language)
    }
}

/// Los textos de un idioma, leídos de un `.ftl`.
pub struct Catalog {
    bundle: FluentBundle<FluentResource>,
    language: Language,
}

impl Catalog {
    /// Los `.ftl` van embebidos: un fallo aquí es de programación y lo detectan los tests.
    pub fn new(language: Language, source: &str) -> Self {
        let resource = FluentResource::try_new(source.to_owned()).expect("archivo .ftl no válido");
        let mut bundle = FluentBundle::new(vec![language.id()]);
        bundle.set_use_isolating(false);
        bundle.add_resource(resource).expect("clave .ftl repetida");
        Self { bundle, language }
    }

    pub fn language(&self) -> Language {
        self.language
    }

    pub fn get(&self, key: &str) -> Option<String> {
        self.format(key, None)
    }

    pub fn format(&self, key: &str, args: Option<&FluentArgs>) -> Option<String> {
        let pattern = self.bundle.get_message(key)?.value()?;
        Some(
            self.bundle
                .format_pattern(pattern, args, &mut Vec::new())
                .into_owned(),
        )
    }

    /// Texto de `key` con sus variables; si falta, la propia clave.
    pub fn text<const N: usize>(&self, key: &str, args: [(&str, FluentValue<'_>); N]) -> String {
        let args = (N > 0).then(|| FluentArgs::from_iter(args));
        self.format(key, args.as_ref())
            .unwrap_or_else(|| key.to_owned())
    }
}

/// Claves de un `.ftl`, en orden. Para los tests de que ambos idiomas tengan las mismas.
pub fn message_keys(source: &str) -> Vec<&str> {
    source
        .lines()
        .filter(|line| !line.starts_with([' ', '#', '.', '*', '[']))
        .filter_map(|line| line.split_once(" = ").map(|(key, _)| key.trim()))
        .collect()
}

/// Comprueba que `es` y `en` definen las mismas claves y que todas se pueden formatear.
/// Devuelve la lista de problemas (vacía si no hay).
pub fn check_sources(es: &str, en: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let (es_keys, en_keys) = (message_keys(es), message_keys(en));
    if es_keys != en_keys {
        for key in es_keys.iter().filter(|k| !en_keys.contains(k)) {
            problems.push(format!("{key} solo está en es"));
        }
        for key in en_keys.iter().filter(|k| !es_keys.contains(k)) {
            problems.push(format!("{key} solo está en en"));
        }
        if problems.is_empty() {
            problems.push("las claves están en distinto orden".into());
        }
    }
    let catalogs = [
        (Catalog::new(Language::Spanish, es), es_keys),
        (Catalog::new(Language::English, en), en_keys),
    ];
    for (catalog, keys) in &catalogs {
        for key in keys {
            if catalog.bundle.get_message(key).is_none() {
                problems.push(format!("{key} no se entiende en {:?}", catalog.language));
            }
        }
    }
    problems
}

#[cfg(test)]
mod tests;
