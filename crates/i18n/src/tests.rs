use super::*;

const ES: &str =
    "hola = Hola\nfiles = { $n ->\n    [one] un archivo\n   *[other] { $n } archivos\n}\n";
const EN: &str = "hola = Hello\nfiles = { $n ->\n    [one] one file\n   *[other] { $n } files\n}\n";

#[test]
fn locales_resolve_to_english_or_spanish() {
    assert_eq!(Language::from_locale("en_US.UTF-8"), Language::English);
    assert_eq!(Language::from_locale("EN-gb"), Language::English);
    assert_eq!(Language::from_locale("es-MX"), Language::Spanish);
    assert_eq!(Language::from_locale("fr_FR"), Language::Spanish);
    assert_eq!(Language::from_locale(""), Language::Spanish);
}

#[test]
fn explicit_preferences_resolve_to_their_language() {
    assert_eq!(LanguagePreference::Spanish.resolve(), Language::Spanish);
    assert_eq!(LanguagePreference::English.resolve(), Language::English);
}

#[test]
fn the_preference_is_read_from_the_settings_json() {
    let read = LanguagePreference::from_settings_json;
    assert_eq!(
        read(r#"{"language": "english"}"#),
        LanguagePreference::English
    );
    assert_eq!(
        read(r#"{"language": "spanish", "theme": "dark"}"#),
        LanguagePreference::Spanish
    );
    assert_eq!(read(r#"{"theme": "dark"}"#), LanguagePreference::System);
    assert_eq!(read("not json"), LanguagePreference::System);
    assert_eq!(
        read(r#"{"language": "klingon"}"#),
        LanguagePreference::System
    );
}

#[test]
fn text_formats_plurals_and_falls_back_to_the_key() {
    let es = Catalog::new(Language::Spanish, ES);
    let en = Catalog::new(Language::English, EN);
    assert_eq!(es.language(), Language::Spanish);
    assert_eq!(es.text("hola", []), "Hola");
    assert_eq!(es.text("files", [("n", 1.into())]), "un archivo");
    assert_eq!(en.text("files", [("n", 3.into())]), "3 files");
    assert_eq!(en.text("missing", []), "missing");
}

#[test]
fn keys_skip_comments_and_variants() {
    assert_eq!(message_keys(ES), ["hola", "files"]);
    assert_eq!(message_keys("# hola = no\nx = y\n"), ["x"]);
}

#[test]
fn check_sources_reports_missing_keys() {
    assert!(check_sources(ES, EN).is_empty());
    let problems = check_sources(ES, "hola = Hello\n");
    assert_eq!(problems, ["files solo está en es"]);
}
