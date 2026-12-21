use clap::{Arg, Command};

use super::*;

#[test]
fn both_languages_define_the_same_valid_keys() {
    assert_eq!(
        midiskscope_i18n::check_sources(ES, EN),
        Vec::<String>::new()
    );
}

#[test]
fn the_variable_wins_over_the_settings_of_the_app() {
    let english = Some(r#"{"language": "english"}"#);
    let spanish = Some(r#"{"language": "spanish"}"#);
    assert_eq!(choose(Some("es"), english), Language::Spanish);
    assert_eq!(choose(Some("en_US.UTF-8"), spanish), Language::English);
    assert_eq!(choose(None, english), Language::English);
    assert_eq!(choose(Some("  "), spanish), Language::Spanish);
    assert_eq!(choose(None, spanish), Language::Spanish);
}

#[test]
fn tests_run_in_english() {
    assert_eq!(language(), Language::English);
    assert_eq!(t("cancelled"), "Cancelled.");
    assert_eq!(tr("clean-freed", [("size", "1 B".into())]), "Freed 1 B.");
    assert_eq!(t("no-such-key"), "no-such-key");
    assert_eq!(decimal_separator(), '.');
}

#[test]
fn localize_replaces_the_help_that_has_a_text() {
    let command = Command::new("tool")
        .subcommand(
            Command::new("scan")
                .about("old")
                .arg(Arg::new("top").long("top").help("old top"))
                .arg(Arg::new("path")),
        )
        .subcommand(Command::new("other").about("kept"));
    let texts = [
        ("help-scan", "Escanear"),
        ("help-scan-top", "Cuántos"),
        ("help-heading-options", "Opciones"),
        ("help-heading-arguments", "Argumentos"),
        ("help-flag-help", "Ayuda"),
    ];
    let get = |key: &str| {
        texts
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.to_string())
    };
    let mut command = command;
    command.build();
    let mut command = localize_with(command, "help", &get);
    let scan = command.find_subcommand_mut("scan").unwrap();
    assert_eq!(scan.get_about().unwrap().to_string(), "Escanear");
    let top = scan.get_arguments().find(|a| a.get_id() == "top").unwrap();
    assert_eq!(top.get_help().unwrap().to_string(), "Cuántos");
    assert_eq!(top.get_help_heading(), Some("Opciones"));
    let path = scan.get_arguments().find(|a| a.get_id() == "path").unwrap();
    assert_eq!(path.get_help_heading(), Some("Argumentos"));
    let help = scan.get_arguments().find(|a| a.get_id() == "help").unwrap();
    assert_eq!(help.get_help().unwrap().to_string(), "Ayuda");
    let other = command.find_subcommand_mut("other").unwrap();
    assert_eq!(other.get_about().unwrap().to_string(), "kept");
}

/// Toda opción y todo comando de la CLI tienen su ayuda en los dos idiomas.
#[test]
fn every_command_and_option_has_its_help_text() {
    fn walk(command: &Command, path: &str, keys: &mut Vec<String>) {
        keys.push(path.to_owned());
        for arg in command.get_arguments() {
            let id = arg.get_id().as_str();
            keys.push(match id {
                "help" | "version" => format!("help-flag-{id}"),
                _ => format!("{path}-{id}"),
            });
        }
        for sub in command.get_subcommands() {
            match sub.get_name() {
                "help" => keys.push("help-subcommand-help".into()),
                name => walk(sub, &format!("{path}-{name}"), keys),
            }
        }
    }
    let mut command = crate::cli_command();
    command.build();
    let mut keys = Vec::new();
    walk(&command, "help", &mut keys);
    let es = Catalog::new(Language::Spanish, ES);
    let en = Catalog::new(Language::English, EN);
    let missing: Vec<_> = keys
        .iter()
        .filter(|key| es.get(key).is_none() || en.get(key).is_none())
        .collect();
    assert!(missing.is_empty(), "faltan: {missing:?}");
}
