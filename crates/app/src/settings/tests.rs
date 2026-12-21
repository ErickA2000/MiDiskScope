//! Los ajustes solo se guardan en un `TempDir`: nunca en la carpeta de configuración real.

use std::fs;

use gpui_kit::TestAppContext;
use tempfile::TempDir;

use super::*;

#[test]
fn settings_file_is_none_in_tests() {
    assert_eq!(settings_file(), None);
}

#[test]
fn load_returns_defaults_when_the_file_is_missing() {
    let dir = TempDir::new().unwrap();
    assert_eq!(
        Settings::load(&dir.path().join("settings.json")),
        Settings::default()
    );
}

#[test]
fn load_returns_defaults_when_the_json_is_corrupt() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("settings.json");
    fs::write(&file, "{ esto no es json").unwrap();
    assert_eq!(Settings::load(&file), Settings::default());
    fs::write(&file, r#"{"language": "klingon"}"#).unwrap();
    assert_eq!(Settings::load(&file), Settings::default());
}

#[test]
fn load_fills_missing_fields_with_defaults() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("settings.json");
    fs::write(&file, r#"{"theme": "dark", "keep_history": false}"#).unwrap();
    let settings = Settings::load(&file);
    assert_eq!(settings.theme, ThemePreference::Dark);
    assert!(!settings.keep_history);
    assert_eq!(settings.language, LanguagePreference::System);
    assert!(settings.excluded.is_empty());
    assert!(!settings.cross_file_systems);
}

#[test]
fn save_then_load_round_trips() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("nested/settings.json");
    let settings = Settings {
        language: LanguagePreference::English,
        theme: ThemePreference::Light,
        excluded: vec![PathBuf::from("/a"), PathBuf::from("/b")],
        cross_file_systems: true,
        keep_history: false,
        fast_ntfs: true,
        window: Some(WindowGeometry {
            x: 10.,
            y: 20.,
            width: 1000.,
            height: 700.,
            maximized: true,
        }),
        start_folder: Some(PathBuf::from("/data")),
        delete_mode: DeletePreference::Permanent,
        show_hidden: false,
        docker_host: Some("unix:///run/docker.sock".into()),
        npm_path: Some(PathBuf::from("/opt/npm")),
        pnpm_path: None,
    };
    settings.save(&file).unwrap();
    assert_eq!(Settings::load(&file), settings);
    assert!(!file.with_extension("json.tmp").exists());
}

#[test]
fn exclude_does_not_duplicate_and_keeps_order() {
    let mut settings = Settings::default();
    assert!(settings.exclude("/b".into()));
    assert!(settings.exclude("/a".into()));
    assert!(!settings.exclude("/b".into()));
    assert_eq!(
        settings.excluded,
        [PathBuf::from("/a"), PathBuf::from("/b")]
    );
}

#[test]
fn scan_options_copy_the_scan_settings() {
    let mut settings = Settings::default();
    let options = settings.scan_options();
    assert!(!options.cross_file_systems && options.excluded.is_empty());
    settings.cross_file_systems = true;
    settings.exclude("/x".into());
    let options = settings.scan_options();
    assert!(options.cross_file_systems);
    assert_eq!(options.excluded, [PathBuf::from("/x")]);
}

#[gpui_kit::test]
fn get_returns_defaults_without_a_store(cx: &mut TestAppContext) {
    cx.update(|cx| assert_eq!(Settings::get(cx), Settings::default()));
}

#[gpui_kit::test]
fn update_without_a_file_changes_only_memory(cx: &mut TestAppContext) {
    cx.update(|cx| {
        init(cx);
        Settings::update(cx, |s| s.cross_file_systems = true);
        assert!(Settings::get(cx).cross_file_systems);
    });
}

#[gpui_kit::test]
fn update_saves_to_the_settings_file(cx: &mut TestAppContext) {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("settings.json");
    cx.update(crate::init);
    cx.update(|cx| {
        init_with_file(file.clone(), cx);
        Settings::update(cx, |s| {
            s.keep_history = false;
            s.exclude("/skip".into());
        });
        assert!(!Settings::get(cx).keep_history);
    });
    let saved = Settings::load(&file);
    assert!(!saved.keep_history);
    assert_eq!(saved.excluded, [PathBuf::from("/skip")]);
}

#[gpui_kit::test]
fn init_with_file_loads_existing_settings(cx: &mut TestAppContext) {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("settings.json");
    fs::write(&file, r#"{"cross_file_systems": true}"#).unwrap();
    cx.update(|cx| {
        init_with_file(file, cx);
        assert!(Settings::get(cx).cross_file_systems);
    });
}

#[test]
fn fast_ntfs_is_off_by_default_and_when_missing_from_the_json() {
    assert!(!Settings::default().fast_ntfs);
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("settings.json");
    fs::write(&file, r#"{"theme": "dark"}"#).unwrap();
    assert!(!Settings::load(&file).fast_ntfs);
    fs::write(&file, r#"{"fast_ntfs": true}"#).unwrap();
    assert!(Settings::load(&file).fast_ntfs);
}

#[test]
fn scan_options_copy_fast_ntfs() {
    let mut settings = Settings::default();
    assert!(!settings.scan_options().fast_ntfs);
    settings.fast_ntfs = true;
    assert!(settings.scan_options().fast_ntfs);
}

#[test]
fn start_folder_and_delete_mode_default_to_home_and_trash() {
    let settings = Settings::default();
    assert_eq!(
        settings.start_folder(Path::new("/home/ana")),
        Path::new("/home/ana")
    );
    assert_eq!(settings.delete_mode, DeletePreference::Trash);
    assert_eq!(settings.delete_mode.mode(), DeleteMode::ToTrash);
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("settings.json");
    fs::write(
        &file,
        r#"{"start_folder": "/data", "delete_mode": "permanent"}"#,
    )
    .unwrap();
    let settings = Settings::load(&file);
    assert_eq!(
        settings.start_folder(Path::new("/home/ana")),
        Path::new("/data")
    );
    assert_eq!(settings.delete_mode.mode(), DeleteMode::Permanent);
}

#[test]
fn hidden_files_are_shown_by_default_and_when_missing_from_the_json() {
    assert!(Settings::default().show_hidden);
    assert!(!Settings::default().scan_options().skip_hidden);
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("settings.json");
    fs::write(&file, r#"{"theme": "dark"}"#).unwrap();
    assert!(Settings::load(&file).show_hidden);
    fs::write(&file, r#"{"show_hidden": false}"#).unwrap();
    let settings = Settings::load(&file);
    assert!(!settings.show_hidden);
    assert!(settings.scan_options().skip_hidden);
}

#[test]
fn tool_settings_default_to_none_and_feed_programs_and_tool_path() {
    let settings = Settings::default();
    assert_eq!(settings.docker_host, None);
    assert_eq!(settings.programs(), Programs::default());
    assert_eq!(settings.tool_path(ToolKind::Npm), None);

    let settings = Settings {
        npm_path: Some("/opt/npm".into()),
        pnpm_path: Some("/opt/pnpm".into()),
        ..Settings::default()
    };
    assert_eq!(
        settings.programs(),
        Programs {
            npm: Some("/opt/npm".into()),
            pnpm: Some("/opt/pnpm".into()),
        }
    );
    assert_eq!(
        settings.tool_path(ToolKind::Npm),
        Some(&PathBuf::from("/opt/npm"))
    );
    assert_eq!(
        settings.tool_path(ToolKind::Pnpm),
        Some(&PathBuf::from("/opt/pnpm"))
    );
}
