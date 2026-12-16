//! Vista Ajustes con ajustes guardados en un `TempDir`; nunca en la configuración real.
//!
//! Los helpers de GPUI no permiten pulsar un control concreto (no hay selectores de prueba en
//! los elementos), así que se prueban las operaciones que cada control invoca.

use std::path::PathBuf;

use gpui_kit::{px, AppContext as _, Entity, TestAppContext, VisualTestContext};
use tempfile::TempDir;

use super::*;

struct Fixture {
    view: Entity<SettingsView>,
    state: Entity<AppState>,
    file: PathBuf,
    _dir: TempDir,
}

fn open(cx: &mut TestAppContext) -> (Fixture, &mut VisualTestContext) {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("settings.json");
    cx.update(crate::init);
    cx.update(|cx| crate::settings::init_with_file(file.clone(), cx));
    cx.executor().allow_parking();
    let state = cx.new(AppState::new);
    let history = dir.path().join("history");
    state.update(cx, |state, _| state.history_dir = Some(history));
    let shared = state.clone();
    let (view, vcx) = cx.add_window_view(move |_, cx| SettingsView::new(shared, cx));
    vcx.simulate_resize(gpui_kit::size(px(1000.), px(900.)));
    let fixture = Fixture {
        view,
        state,
        file,
        _dir: dir,
    };
    (fixture, vcx)
}

fn settings(cx: &mut VisualTestContext) -> Settings {
    cx.update(|_, cx| Settings::get(cx))
}

#[gpui_kit::test]
fn renders_with_the_default_settings(cx: &mut TestAppContext) {
    let (_fixture, cx) = open(cx);
    assert_eq!(settings(cx), Settings::default());
}

#[gpui_kit::test]
fn excluding_a_folder_saves_it_and_removing_it_clears_it(cx: &mut TestAppContext) {
    let (fixture, cx) = open(cx);
    let folder = PathBuf::from("/some/cache");
    fixture
        .view
        .update(cx, |view, cx| view.exclude(folder.clone(), cx));
    cx.simulate_resize(gpui_kit::size(px(1001.), px(900.)));
    assert_eq!(settings(cx).excluded, std::slice::from_ref(&folder));
    assert_eq!(
        Settings::load(&fixture.file).excluded,
        std::slice::from_ref(&folder)
    );

    fixture.view.update(cx, |view, cx| view.include(folder, cx));
    cx.simulate_resize(gpui_kit::size(px(1002.), px(900.)));
    assert!(settings(cx).excluded.is_empty());
    assert!(Settings::load(&fixture.file).excluded.is_empty());
}

#[gpui_kit::test]
fn including_a_folder_keeps_the_others(cx: &mut TestAppContext) {
    let (fixture, cx) = open(cx);
    fixture.view.update(cx, |view, cx| {
        view.exclude("/b".into(), cx);
        view.exclude("/a".into(), cx);
        view.exclude("/a".into(), cx);
        view.include("/b".into(), cx);
    });
    assert_eq!(settings(cx).excluded, [PathBuf::from("/a")]);
}

#[gpui_kit::test]
fn cross_file_systems_switch_saves_the_setting(cx: &mut TestAppContext) {
    let (fixture, cx) = open(cx);
    for value in [true, false] {
        fixture
            .view
            .update(cx, |view, cx| view.set_cross_file_systems(value, cx));
        assert_eq!(settings(cx).cross_file_systems, value);
        assert_eq!(Settings::load(&fixture.file).cross_file_systems, value);
        assert_eq!(settings(cx).scan_options().cross_file_systems, value);
    }
}

#[gpui_kit::test]
fn fast_ntfs_switch_saves_the_setting_and_reaches_the_scan_options(cx: &mut TestAppContext) {
    let (fixture, cx) = open(cx);
    assert!(!settings(cx).fast_ntfs);
    for value in [true, false] {
        fixture
            .view
            .update(cx, |view, cx| view.set_fast_ntfs(value, cx));
        assert_eq!(settings(cx).fast_ntfs, value);
        assert_eq!(Settings::load(&fixture.file).fast_ntfs, value);
        assert_eq!(settings(cx).scan_options().fast_ntfs, value);
    }
}

#[gpui_kit::test]
fn history_switch_saves_the_setting_and_clears_the_folder(cx: &mut TestAppContext) {
    let (fixture, cx) = open(cx);
    let history = fixture.state.read_with(cx, |s, _| s.history_dir.clone());
    let history = history.unwrap();
    std::fs::create_dir_all(&history).unwrap();
    std::fs::write(history.join("x.json.gz"), b"x").unwrap();

    fixture
        .state
        .update(cx, |state, cx| state.set_keep_history(false, cx));
    assert!(!settings(cx).keep_history);
    assert!(!Settings::load(&fixture.file).keep_history);
    for _ in 0..1000 {
        cx.run_until_parked();
        if !history.exists() {
            break;
        }
        std::thread::yield_now();
    }
    assert!(!history.exists());

    fixture
        .state
        .update(cx, |state, cx| state.set_keep_history(true, cx));
    assert!(Settings::load(&fixture.file).keep_history);
}

#[gpui_kit::test]
fn start_folder_and_delete_mode_are_saved(cx: &mut TestAppContext) {
    let (fixture, cx) = open(cx);
    let folder = PathBuf::from("/data/projects");
    fixture.view.update(cx, |view, cx| {
        view.set_start_folder(Some(folder.clone()), cx)
    });
    fixture.view.update(cx, |view, cx| {
        view.set_delete_mode(DeletePreference::Permanent, cx)
    });
    cx.run_until_parked();
    let saved = Settings::load(&fixture.file);
    assert_eq!(saved.start_folder, Some(folder));
    assert_eq!(saved.delete_mode, DeletePreference::Permanent);

    fixture
        .view
        .update(cx, |view, cx| view.set_start_folder(None, cx));
    assert_eq!(Settings::load(&fixture.file).start_folder, None);
    let home = fixture.state.read_with(cx, |s, _| s.home.clone());
    assert_eq!(settings(cx).start_folder(&home), home);
}
