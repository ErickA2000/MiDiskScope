//! Vista Duplicados (E1): filas, subtítulo, estados vacíos y la tecla Suprimir. Los archivos
//! viven en un `TempDir` y nunca se borra nada: solo se llega al diálogo de confirmación.

use std::cell::RefCell;
use std::fs;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::{Root, WindowExt as _};
use gpui_kit::{px, AppContext as _, Entity, TestAppContext, VisualTestContext};
use midiskscope_scanner::{DuplicateFile, DuplicateGroup};
use tempfile::TempDir;

use super::*;
use crate::i18n::{set_language, Language};

struct Env {
    view: Entity<DuplicatesView>,
    state: Entity<AppState>,
}

fn open(cx: &mut TestAppContext) -> (Env, &mut VisualTestContext) {
    cx.update(crate::init);
    cx.update(|cx| set_language(Language::English, cx));
    cx.executor().allow_parking();
    let state = cx.new(AppState::new);
    let host = state.clone();
    let slot = Rc::new(RefCell::new(None));
    let sink = slot.clone();
    let (_, vcx) = cx.add_window_view(move |window, cx| {
        let view = cx.new(|cx| DuplicatesView::new(host, cx));
        *sink.borrow_mut() = Some(view.clone());
        Root::new(view, window, cx)
    });
    vcx.simulate_resize(gpui_kit::size(px(1200.), px(800.)));
    let view = slot.borrow_mut().take().unwrap();
    (Env { view, state }, vcx)
}

fn focus(env: &Env, cx: &mut VisualTestContext) {
    cx.update(|window, cx| env.view.update(cx, |v, cx| v.focus(window, cx)));
}

fn has_dialog(cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| window.has_active_dialog(cx))
}

/// Dos grupos, de dos y tres copias, con archivos reales en `dir`.
fn put_groups(env: &Env, dir: &TempDir, cx: &mut VisualTestContext) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let mut groups = Vec::new();
    for (g, copies) in [2usize, 3].into_iter().enumerate() {
        let mut files = Vec::new();
        for c in 0..copies {
            let path = dir.path().join(format!("g{g}-c{c}.bin"));
            fs::write(&path, vec![b'x'; 16]).unwrap();
            files.push(DuplicateFile {
                path: path.clone(),
                modified: 1_000 + c as i64,
            });
            paths.push(path);
        }
        groups.push(DuplicateGroup { size: 16, files });
    }
    env.state.update(cx, |s, cx| {
        s.duplicates.groups = Some(Arc::new(groups));
        cx.notify();
    });
    cx.run_until_parked();
    paths
}

fn subtitle(env: &Env, cx: &mut VisualTestContext) -> Option<String> {
    let text = env.view.read_with(cx, |v, cx| v.subtitle(cx));
    text.map(|text| text.to_string())
}

#[gpui_kit::test]
fn without_results_there_are_no_rows_and_no_subtitle(cx: &mut TestAppContext) {
    let (env, cx) = open(cx);
    assert!(env.view.read_with(cx, |v, cx| v.rows(cx)).is_empty());
    assert_eq!(subtitle(&env, cx), None);
}

#[gpui_kit::test]
fn rows_are_a_header_followed_by_the_files_of_each_group(cx: &mut TestAppContext) {
    let (env, cx) = open(cx);
    let dir = TempDir::new().unwrap();
    put_groups(&env, &dir, cx);
    let rows = env.view.read_with(cx, |v, cx| v.rows(cx));
    assert_eq!(
        rows,
        [
            Row::Group(0),
            Row::File(0, 0),
            Row::File(0, 1),
            Row::Group(1),
            Row::File(1, 0),
            Row::File(1, 1),
            Row::File(1, 2),
        ]
    );
}

#[gpui_kit::test]
fn the_subtitle_counts_groups_and_what_keeping_one_copy_frees(cx: &mut TestAppContext) {
    let (env, cx) = open(cx);
    let dir = TempDir::new().unwrap();
    put_groups(&env, &dir, cx);
    let text = subtitle(&env, cx).unwrap();
    let freed = cx.update(|_, cx| format::size(16 * 3, cx));
    assert!(text.contains('2'), "{text}");
    assert!(text.contains(&freed), "{text} no dice {freed}");
}

#[gpui_kit::test]
fn a_search_with_no_duplicates_shows_zero_groups(cx: &mut TestAppContext) {
    let (env, cx) = open(cx);
    env.state.update(cx, |s, cx| {
        s.duplicates.groups = Some(Arc::new(Vec::new()));
        cx.notify();
    });
    cx.run_until_parked();
    assert!(env.view.read_with(cx, |v, cx| v.rows(cx)).is_empty());
    assert!(subtitle(&env, cx).is_some());
}

#[gpui_kit::test]
fn delete_does_nothing_in_every_empty_state(cx: &mut TestAppContext) {
    // Sin escaneo, sin buscar aún y sin duplicados no hay nada que borrar ni botones sin
    // función: Suprimir no abre ningún diálogo.
    let (env, cx) = open(cx);
    focus(&env, cx);
    cx.simulate_keystrokes("delete");
    cx.run_until_parked();
    assert!(!has_dialog(cx));

    env.state.update(cx, |s, cx| {
        s.duplicates.groups = Some(Arc::new(Vec::new()));
        cx.notify();
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("delete");
    cx.run_until_parked();
    assert!(!has_dialog(cx));
}

#[gpui_kit::test]
fn the_empty_states_cannot_start_a_search_without_a_finished_scan(cx: &mut TestAppContext) {
    let (env, cx) = open(cx);
    assert!(!env.state.read_with(cx, |s, _| s.can_find_duplicates()));
    env.state.update(cx, |s, cx| s.find_duplicates(cx));
    cx.run_until_parked();
    env.state.read_with(cx, |s, _| {
        assert!(s.duplicates.search.is_none() && s.duplicates.groups.is_none());
    });
}

#[gpui_kit::test]
fn delete_without_a_selection_does_not_open_the_confirmation(cx: &mut TestAppContext) {
    let (env, cx) = open(cx);
    let dir = TempDir::new().unwrap();
    put_groups(&env, &dir, cx);
    focus(&env, cx);
    cx.simulate_keystrokes("delete");
    cx.run_until_parked();
    assert!(!has_dialog(cx));
}

#[gpui_kit::test]
fn delete_with_a_selection_opens_the_confirmation_and_deletes_nothing(cx: &mut TestAppContext) {
    let (env, cx) = open(cx);
    let dir = TempDir::new().unwrap();
    let paths = put_groups(&env, &dir, cx);
    env.state.update(cx, |s, cx| {
        s.set_duplicate_selected(paths[1].clone(), true, cx)
    });
    focus(&env, cx);
    cx.simulate_keystrokes("delete");
    cx.run_until_parked();
    assert!(has_dialog(cx));
    assert!(
        paths.iter().all(|path| path.exists()),
        "solo se pide confirmar"
    );
}

#[gpui_kit::test]
fn delete_outside_the_view_context_does_nothing(cx: &mut TestAppContext) {
    let (env, cx) = open(cx);
    let dir = TempDir::new().unwrap();
    let paths = put_groups(&env, &dir, cx);
    env.state.update(cx, |s, cx| {
        s.set_duplicate_selected(paths[1].clone(), true, cx)
    });
    // Sin foco en la vista, el atajo con contexto no le llega.
    cx.simulate_keystrokes("delete");
    cx.run_until_parked();
    assert!(!has_dialog(cx));
}
