//! Cambiar la ruta de npm o pnpm: la herramienta falsa sigue siendo la misma y los ajustes
//! solo viven en memoria o en un `TempDir`.

use tempfile::TempDir;

use super::*;
use crate::settings::Settings;

fn saved(cx: &mut TestAppContext) -> Settings {
    cx.update(|cx| Settings::get(cx))
}

#[gpui_kit::test]
fn a_tool_path_is_saved_and_can_be_cleared(cx: &mut TestAppContext) {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("settings.json");
    cx.update(|cx| crate::settings::init_with_file(file.clone(), cx));
    let state = fake_state(cx, tools());

    state.update(cx, |s, cx| {
        s.set_tool_path(ToolKind::Npm, Some("/opt/npm".into()), cx);
        s.set_tool_path(ToolKind::Pnpm, Some("/opt/pnpm".into()), cx);
    });
    let settings = saved(cx);
    assert_eq!(settings.npm_path, Some("/opt/npm".into()));
    assert_eq!(settings.pnpm_path, Some("/opt/pnpm".into()));
    let on_disk = Settings::load(&file);
    assert_eq!(on_disk.npm_path, Some("/opt/npm".into()));
    assert_eq!(on_disk.pnpm_path, Some("/opt/pnpm".into()));

    state.update(cx, |s, cx| s.set_tool_path(ToolKind::Npm, None, cx));
    assert_eq!(saved(cx).npm_path, None);
    assert_eq!(saved(cx).pnpm_path, Some("/opt/pnpm".into()));
    assert_eq!(Settings::load(&file).npm_path, None);
}

#[gpui_kit::test]
fn an_unchanged_path_does_nothing(cx: &mut TestAppContext) {
    let state = fake_state(cx, tools());
    load(cx, &state);
    state.update(cx, |s, cx| s.set_tool_path(ToolKind::Npm, None, cx));
    state.read_with(cx, |s, _| {
        assert!(s.node.tools.is_some());
        assert_eq!(s.node.installed, Some(true));
    });
}

#[gpui_kit::test]
fn a_changed_path_reads_the_tools_again_and_keeps_the_projects(cx: &mut TestAppContext) {
    let state = fake_state(cx, tools());
    load(cx, &state);
    let found = state.read_with(cx, |s, _| s.node.projects.len());
    assert!(found > 0);

    state.update(cx, |s, cx| {
        s.set_tool_path(ToolKind::Pnpm, Some("/opt/pnpm".into()), cx)
    });
    state.read_with(cx, |s, _| {
        assert!(s.node.tools.is_none(), "se vuelve a leer");
        assert_eq!(s.node.installed, None);
        assert_eq!(s.node.projects.len(), found);
        assert!(s.node.inspecting.is_some());
    });
    wait_until(cx, &state, |s| s.node.tools.is_some());
    state.read_with(cx, |s, _| {
        assert_eq!(s.node.installed, Some(true));
        assert_eq!(s.node.projects.len(), found);
    });
}

#[gpui_kit::test]
fn tools_are_not_read_again_if_they_were_never_read(cx: &mut TestAppContext) {
    let state = fake_state(cx, tools());
    state.update(cx, |s, cx| {
        s.set_tool_path(ToolKind::Npm, Some("/opt/npm".into()), cx)
    });
    state.read_with(cx, |s, _| assert!(s.node.inspecting.is_none()));
    wait_until(cx, &state, |s| s.node.installed.is_some());
    state.read_with(cx, |s, _| {
        assert_eq!(s.node.installed, Some(true));
        assert!(s.node.tools.is_none());
    });
}

#[gpui_kit::test]
fn a_changed_path_cancels_a_reading_in_progress(cx: &mut TestAppContext) {
    let state = fake_state(cx, tools());
    let token = CancelToken::new();
    state.update(cx, |s, _| s.node.inspecting = Some(token.clone()));
    state.update(cx, |s, cx| {
        s.set_tool_path(ToolKind::Npm, Some("/opt/npm".into()), cx)
    });
    assert!(token.is_cancelled());
}
