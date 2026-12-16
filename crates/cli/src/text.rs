//! Textos de la CLI con Fluent, en el idioma de la app (MEJORAS C6).
//!
//! El idioma sale, por orden, de `MIDISKSCOPE_LANG` (`es` o `en`), del `settings.json` de la
//! app y del sistema. Los tests de la crate usan siempre inglés.

use std::path::PathBuf;

use clap::Command;
use midiskscope_i18n::{Catalog, FluentValue, Language, LanguagePreference};

const ES: &str = include_str!("../locales/es.ftl");
const EN: &str = include_str!("../locales/en.ftl");

/// Variable de entorno que fija el idioma de la CLI.
pub const LANGUAGE_VARIABLE: &str = "MIDISKSCOPE_LANG";

thread_local! {
    static CATALOG: Catalog = catalog(language());
}

fn catalog(language: Language) -> Catalog {
    match language {
        Language::Spanish => Catalog::new(Language::Spanish, ES),
        Language::English => Catalog::new(Language::English, EN),
    }
}

/// El idioma de esta ejecución.
pub fn language() -> Language {
    if cfg!(test) {
        return Language::English;
    }
    let variable = std::env::var(LANGUAGE_VARIABLE).ok();
    let settings = settings_file().and_then(|file| std::fs::read_to_string(file).ok());
    choose(variable.as_deref(), settings.as_deref())
}

/// Elige el idioma: la variable si tiene valor, si no la preferencia guardada por la app.
pub fn choose(variable: Option<&str>, settings: Option<&str>) -> Language {
    match variable.map(str::trim).filter(|value| !value.is_empty()) {
        Some(value) => Language::from_locale(value),
        None => settings
            .map(LanguagePreference::from_settings_json)
            .unwrap_or_default()
            .resolve(),
    }
}

/// El mismo archivo de ajustes que usa la app.
pub(crate) fn settings_file() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("midiskscope/settings.json"))
}

/// Texto de `key`; si falta, la propia clave.
pub fn t(key: &str) -> String {
    CATALOG.with(|catalog| catalog.text(key, []))
}

/// Texto de `key` con sus variables.
pub fn tr<const N: usize>(key: &str, args: [(&str, FluentValue<'_>); N]) -> String {
    CATALOG.with(|catalog| catalog.text(key, args))
}

/// Separador decimal de los tamaños.
pub fn decimal_separator() -> char {
    CATALOG.with(|catalog| match catalog.language() {
        Language::Spanish => ',',
        Language::English => '.',
    })
}

/// La ayuda de `command` y sus subcomandos en el idioma activo. La de cada comando es
/// `help-<ruta>` y la de cada opción `help-<ruta>-<opción>` (p. ej. `help-scan-top`); lo que
/// no tenga texto se queda como está.
pub fn localize(command: Command) -> Command {
    let mut command = command;
    command.build();
    localize_with(command, "help", &|key| {
        CATALOG.with(|catalog| catalog.get(key))
    })
}

fn localize_with(
    mut command: Command,
    path: &str,
    get: &dyn Fn(&str) -> Option<String>,
) -> Command {
    if let Some(about) = get(path) {
        command = command.about(about);
    }
    let usage = get("help-heading-usage").unwrap_or_else(|| "Usage:".into());
    command = command
        .help_template(format!(
            "{{about-with-newline}}\n{usage} {{usage}}\n\n{{all-args}}{{after-help}}"
        ))
        .subcommand_help_heading(get("help-heading-commands").unwrap_or_else(|| "Commands".into()));
    let options = get("help-heading-options").unwrap_or_else(|| "Options".into());
    let arguments = get("help-heading-arguments").unwrap_or_else(|| "Arguments".into());
    let ids: Vec<String> = command
        .get_arguments()
        .map(|arg| arg.get_id().to_string())
        .collect();
    for id in ids {
        // `help` y `version` son las de clap: sus textos son comunes a todos los comandos.
        let key = match id.as_str() {
            "help" | "version" => format!("help-flag-{id}"),
            _ => format!("{path}-{id}"),
        };
        let help = get(&key);
        command = command.mut_arg(id, |arg| {
            let heading = if arg.is_positional() {
                arguments.clone()
            } else {
                options.clone()
            };
            let arg = arg.help_heading(heading);
            match help {
                Some(help) => arg.help(help),
                None => arg,
            }
        });
    }
    let names: Vec<String> = command
        .get_subcommands()
        .map(|sub| sub.get_name().to_owned())
        .collect();
    for name in names {
        // El subcomando `help` lo genera clap: un texto común y sin entrar en sus hijos.
        if name == "help" {
            if let Some(about) = get("help-subcommand-help") {
                command = command.mut_subcommand(name, |sub| sub.about(about));
            }
            continue;
        }
        let sub_path = format!("{path}-{name}");
        command = command.mut_subcommand(name, |sub| localize_with(sub, &sub_path, get));
    }
    command
}

#[cfg(test)]
mod tests;
