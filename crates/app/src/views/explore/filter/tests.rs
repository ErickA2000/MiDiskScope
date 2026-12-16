//! Pestaña «Filtrar»: etiquetas de los desplegables y el cálculo en segundo plano sobre el
//! árbol de un `TempDir`.

use std::fs;
use std::path::Path;

use gpui_kit::{px, Entity, TestAppContext, VisualTestContext};
use tempfile::TempDir;

use super::*;
use crate::i18n::{set_language, Language};
use crate::state::AppState;
use crate::views::explore::tabs::Tab;

fn open(
    cx: &mut TestAppContext,
) -> (
    Entity<AppState>,
    Entity<ExploreView>,
    &mut VisualTestContext,
) {
    cx.update(crate::init);
    cx.update(|cx| set_language(Language::English, cx));
    cx.executor().allow_parking();
    let state = cx.new(AppState::new);
    let for_view = state.clone();
    let (view, cx) = cx.add_window_view(|window, cx| ExploreView::new(for_view, window, cx));
    cx.simulate_resize(gpui_kit::size(px(1280.), px(800.)));
    (state, view, cx)
}

/// root/{a/f.bin 40, d.txt 100}
fn sample() -> TempDir {
    let dir = TempDir::new().unwrap();
    fs::create_dir_all(dir.path().join("a")).unwrap();
    fs::write(dir.path().join("a/f.bin"), vec![b'x'; 40]).unwrap();
    fs::write(dir.path().join("d.txt"), vec![b'x'; 100]).unwrap();
    dir
}

fn scanned(state: &Entity<AppState>, root: &Path, cx: &mut VisualTestContext) {
    let root = root.to_owned();
    state.update(cx, |s, cx| s.start_scan(root, cx));
    for _ in 0..10_000 {
        cx.run_until_parked();
        if state.read_with(cx, |s, _| !s.is_scanning()) {
            return;
        }
        std::thread::yield_now();
    }
    panic!("el escaneo no terminó");
}

fn wait_result(view: &Entity<ExploreView>, cx: &mut VisualTestContext) -> Filtered {
    for _ in 0..10_000 {
        cx.run_until_parked();
        if let Some(result) = view.read_with(cx, |v, _| v.filter.result.clone()) {
            return result;
        }
        std::thread::yield_now();
    }
    panic!("el filtro no terminó");
}

fn refresh(view: &Entity<ExploreView>, cx: &mut VisualTestContext) {
    view.update(cx, |v, cx| v.refresh_filter(cx));
}

fn set_filter(view: &Entity<ExploreView>, filter: FileFilter, cx: &mut VisualTestContext) {
    view.update(cx, |v, _| v.filter.filter = filter);
}

#[gpui_kit::test]
fn age_label_says_any_days_or_years(cx: &mut TestAppContext) {
    cx.update(crate::init);
    cx.update(|cx| set_language(Language::English, cx));
    let label = |days, cx: &mut TestAppContext| cx.update(|cx| age_label(days, cx).to_string());
    assert_eq!(label(None, cx), "any");
    assert_eq!(label(Some(30), cx), "> 30 days");
    assert_eq!(label(Some(90), cx), "> 90 days");
    assert_eq!(label(Some(365), cx), "> 1 year");
    assert_eq!(label(Some(730), cx), "> 2 years");
}

#[gpui_kit::test]
fn size_label_says_any_or_the_minimum(cx: &mut TestAppContext) {
    cx.update(crate::init);
    cx.update(|cx| set_language(Language::English, cx));
    let (any, ten) = cx.update(|cx| (size_label(0, cx), size_label(10 * MIB, cx)));
    assert_eq!(any.as_ref(), "any");
    let expected = cx.update(|cx| format!("≥ {}", format::size(10 * MIB, cx)));
    assert_eq!(ten.as_ref(), expected);
    assert!(ten.contains("10"), "{ten}");
}

#[test]
fn offered_ages_and_sizes_start_without_a_filter_and_only_grow() {
    assert_eq!(AGES[0], None);
    assert_eq!(SIZES[0], 0);
    let days: Vec<u32> = AGES.iter().flatten().copied().collect();
    assert_eq!(days.len(), AGES.len() - 1);
    assert!(days.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(SIZES.windows(2).all(|pair| pair[0] < pair[1]));
}

#[gpui_kit::test]
fn refreshing_without_a_scan_leaves_no_result(cx: &mut TestAppContext) {
    let (_, view, cx) = open(cx);
    refresh(&view, cx);
    cx.run_until_parked();
    assert!(view.read_with(cx, |v, _| v.filter.result.is_none()));
}

#[gpui_kit::test]
fn an_empty_filter_matches_every_file(cx: &mut TestAppContext) {
    let (state, view, cx) = open(cx);
    let dir = sample();
    scanned(&state, dir.path(), cx);
    refresh(&view, cx);
    let result = wait_result(&view, cx);
    assert_eq!((result.count, result.size), (2, 140));
    assert_eq!(result.files.len(), 2);
}

#[gpui_kit::test]
fn the_minimum_size_keeps_only_the_big_files(cx: &mut TestAppContext) {
    let (state, view, cx) = open(cx);
    let dir = sample();
    scanned(&state, dir.path(), cx);
    set_filter(
        &view,
        FileFilter {
            min_size: 50,
            ..FileFilter::default()
        },
        cx,
    );
    refresh(&view, cx);
    let result = wait_result(&view, cx);
    assert_eq!((result.count, result.size), (1, 100));
}

#[gpui_kit::test]
fn a_filter_nothing_matches_gives_an_empty_result(cx: &mut TestAppContext) {
    let (state, view, cx) = open(cx);
    let dir = sample();
    scanned(&state, dir.path(), cx);
    set_filter(
        &view,
        FileFilter {
            extension: Some("zzz".into()),
            ..FileFilter::default()
        },
        cx,
    );
    refresh(&view, cx);
    let result = wait_result(&view, cx);
    assert_eq!(result, Filtered::default());
}

#[gpui_kit::test]
fn a_recent_file_is_not_older_than_a_month(cx: &mut TestAppContext) {
    let (state, view, cx) = open(cx);
    let dir = sample();
    scanned(&state, dir.path(), cx);
    set_filter(
        &view,
        FileFilter {
            older_than_days: Some(30),
            ..FileFilter::default()
        },
        cx,
    );
    refresh(&view, cx);
    assert_eq!(wait_result(&view, cx).count, 0);
}

#[gpui_kit::test]
fn refreshing_clears_the_result_until_the_new_one_arrives(cx: &mut TestAppContext) {
    let (state, view, cx) = open(cx);
    let dir = sample();
    scanned(&state, dir.path(), cx);
    refresh(&view, cx);
    wait_result(&view, cx);
    refresh(&view, cx);
    assert!(view.read_with(cx, |v, _| v.filter.result.is_none()));
    wait_result(&view, cx);
}

#[gpui_kit::test]
fn the_last_filter_wins_when_it_changes_while_computing(cx: &mut TestAppContext) {
    let (state, view, cx) = open(cx);
    let dir = sample();
    scanned(&state, dir.path(), cx);
    refresh(&view, cx);
    // Cambia antes de dejar correr la primera tarea.
    set_filter(
        &view,
        FileFilter {
            min_size: 50,
            ..FileFilter::default()
        },
        cx,
    );
    refresh(&view, cx);
    let result = wait_result(&view, cx);
    assert_eq!(result.count, 1);
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |v, _| v.filter.result.clone()),
        Some(result)
    );
}

#[gpui_kit::test]
fn new_scan_data_recomputes_the_filter_when_its_tab_is_open(cx: &mut TestAppContext) {
    let (state, view, cx) = open(cx);
    let dir = sample();
    scanned(&state, dir.path(), cx);
    view.update(cx, |v, _| v.tab = Tab::Filter);
    refresh(&view, cx);
    assert_eq!(wait_result(&view, cx).count, 2);

    fs::write(dir.path().join("a/new.bin"), vec![b'x'; 10]).unwrap();
    scanned(&state, dir.path(), cx);
    assert_eq!(wait_result(&view, cx).count, 3);
}

#[gpui_kit::test]
fn new_scan_data_drops_the_result_when_another_tab_is_open(cx: &mut TestAppContext) {
    let (state, view, cx) = open(cx);
    let dir = sample();
    scanned(&state, dir.path(), cx);
    refresh(&view, cx);
    wait_result(&view, cx);
    view.update(cx, |v, _| v.tab = Tab::Types);
    scanned(&state, dir.path(), cx);
    cx.run_until_parked();
    assert!(view.read_with(cx, |v, _| v.filter.result.is_none()));
}

#[gpui_kit::test]
fn the_filter_tab_renders_with_and_without_results(cx: &mut TestAppContext) {
    let (state, view, cx) = open(cx);
    view.update(cx, |v, _| v.tab = Tab::Filter);
    cx.run_until_parked();
    let dir = sample();
    scanned(&state, dir.path(), cx);
    refresh(&view, cx);
    wait_result(&view, cx);
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |v, _| v.tab), Tab::Filter);
}
