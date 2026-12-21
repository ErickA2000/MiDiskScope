//! Vista Aplicaciones con el inventario falso: orden, filtros, contadores y subtítulo.

use std::sync::Arc;

use gpui_kit::{Entity, TestAppContext, VisualTestContext};
use midiskscope_apps::Source;

use super::uninstall::details;
use super::*;
use crate::state::{fake_app, fake_apps, AppsState, FakeInventory};

fn names(apps: &[InstalledApp], rows: &[usize]) -> Vec<String> {
    rows.iter().map(|&i| apps[i].name.clone()).collect()
}

#[test]
fn by_default_the_biggest_go_first_and_unknown_sizes_last() {
    let apps = fake_apps();
    let rows = visible(&apps, None, "", AppSort::default());
    assert_eq!(
        names(&apps, &rows),
        [
            "Android Studio",
            "Steam",
            "LibreOffice",
            "Visual Studio Code",
            "Blender",
            "fprintd"
        ]
    );
}

#[test]
fn unknown_sizes_stay_last_when_ascending() {
    let apps = fake_apps();
    let sort = AppSort {
        column: AppColumn::Size,
        descending: false,
    };
    let rows = visible(&apps, None, "", sort);
    assert_eq!(names(&apps, &rows).first().unwrap(), "Blender");
    assert_eq!(names(&apps, &rows).last().unwrap(), "fprintd");
}

#[test]
fn names_sort_without_case() {
    let apps = fake_apps();
    let sort = AppSort {
        column: AppColumn::Name,
        descending: false,
    };
    let rows = visible(&apps, None, "", sort);
    assert_eq!(
        names(&apps, &rows)[..3],
        ["Android Studio", "Blender", "fprintd"]
    );
}

#[test]
fn source_and_search_filter_together() {
    let apps = fake_apps();
    let flatpak = visible(&apps, Some(Source::Flatpak), "", AppSort::default());
    assert_eq!(names(&apps, &flatpak), ["Android Studio", "Steam"]);
    let studio = visible(&apps, None, "  STUDIO ", AppSort::default());
    assert_eq!(
        names(&apps, &studio),
        ["Android Studio", "Visual Studio Code"]
    );
    let none = visible(&apps, Some(Source::Snap), "studio", AppSort::default());
    assert!(none.is_empty());
}

#[test]
fn counts_follow_the_order_of_sources() {
    let counts = counts(&fake_apps());
    assert_eq!(
        counts,
        [(Source::Apt, 3), (Source::Flatpak, 2), (Source::Snap, 1)]
    );
}

fn open(cx: &mut TestAppContext) -> (Entity<AppsView>, Entity<AppState>, &mut VisualTestContext) {
    cx.update(crate::init);
    cx.executor().allow_parking();
    let state = cx.new(AppState::new);
    state.update(cx, |s, _| {
        s.apps = AppsState::with_inventory(Arc::new(FakeInventory::new(fake_apps())));
    });
    let view_state = state.clone();
    let (view, cx) = cx.add_window_view(move |window, cx| AppsView::new(view_state, window, cx));
    (view, state, cx)
}

fn load(cx: &mut VisualTestContext, state: &Entity<AppState>) {
    state.update(cx, |s, cx| s.load_apps(cx));
    for _ in 0..10_000 {
        cx.run_until_parked();
        if state.read_with(cx, |s, _| s.apps.apps.is_some()) {
            return;
        }
        std::thread::yield_now();
    }
    panic!("la lectura no terminó");
}

#[gpui_kit::test]
fn the_subtitle_counts_apps_size_and_unknowns(cx: &mut TestAppContext) {
    let (view, state, cx) = open(cx);
    assert_eq!(view.read_with(cx, |v, cx| v.subtitle(cx)), None);
    load(cx, &state);
    let subtitle = view.read_with(cx, |v, cx| v.subtitle(cx)).unwrap();
    assert_eq!(
        subtitle.as_ref(),
        "6 aplicaciones · 7,2 GiB · tamaño desconocido en 1"
    );
}

#[gpui_kit::test]
fn sorting_by_the_same_column_flips_it(cx: &mut TestAppContext) {
    let (view, _, cx) = open(cx);
    view.update(cx, |v, cx| v.sort_by(AppColumn::Size, cx));
    assert!(!view.read_with(cx, |v, _| v.sort.descending));
    view.update(cx, |v, cx| v.sort_by(AppColumn::Name, cx));
    let sort = view.read_with(cx, |v, _| v.sort);
    assert_eq!(sort.column, AppColumn::Name);
    assert!(!sort.descending, "los nombres empiezan por la A");
    view.update(cx, |v, cx| v.sort_by(AppColumn::Installed, cx));
    assert!(
        view.read_with(cx, |v, _| v.sort.descending),
        "lo más reciente primero"
    );
}

#[gpui_kit::test]
fn the_table_draws_only_the_filtered_rows(cx: &mut TestAppContext) {
    let (view, state, cx) = open(cx);
    load(cx, &state);
    view.update(cx, |v, cx| v.set_source(Some(Source::Snap), cx));
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |v, _| v.rows.len()), 1);
}

#[gpui_kit::test]
fn details_tell_source_package_and_size(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let app = fake_app("LibreOffice", Some(1126 * 1024 * 1024), Source::Apt);
    let text = cx.update(|cx| details(&app, cx));
    assert_eq!(
        text.as_ref(),
        "Origen: apt · paquete libreoffice · liberaría ≈ 1,1 GiB"
    );
    let unknown = fake_app("fprintd", None, Source::Apt);
    let text = cx.update(|cx| details(&unknown, cx));
    assert_eq!(text.as_ref(), "Origen: apt · paquete fprintd");
}

fn sorted_by_installed(apps: &[InstalledApp], descending: bool) -> Vec<String> {
    let sort = AppSort {
        column: AppColumn::Installed,
        descending,
    };
    let rows = visible(apps, None, "", sort);
    names(apps, &rows)
}

fn dated(name: &str, installed: Option<i64>) -> InstalledApp {
    let mut app = fake_app(name, Some(1), Source::Apt);
    app.installed = installed;
    app
}

#[test]
fn unknown_install_dates_go_last_in_both_directions() {
    let apps = vec![
        dated("unknown", None),
        dated("old", Some(100)),
        dated("new", Some(200)),
    ];
    assert_eq!(sorted_by_installed(&apps, true), ["new", "old", "unknown"]);
    assert_eq!(sorted_by_installed(&apps, false), ["old", "new", "unknown"]);
}

#[test]
fn equal_values_fall_back_to_the_name() {
    let apps = vec![dated("b", Some(5)), dated("a", Some(5)), dated("c", None)];
    assert_eq!(sorted_by_installed(&apps, true), ["a", "b", "c"]);
}

#[test]
fn names_sort_descending_and_nothing_to_show_is_empty() {
    let apps = fake_apps();
    let sort = AppSort {
        column: AppColumn::Name,
        descending: true,
    };
    let rows = visible(&apps, None, "", sort);
    assert_eq!(names(&apps, &rows).first().unwrap(), "Visual Studio Code");
    assert!(visible(&[], None, "", AppSort::default()).is_empty());
    assert!(counts(&[]).is_empty());
}

#[test]
fn a_blank_search_shows_everything() {
    let apps = fake_apps();
    let rows = visible(&apps, None, "   ", AppSort::default());
    assert_eq!(rows.len(), apps.len());
}

#[gpui_kit::test]
fn changing_the_source_chip_changes_the_rows(cx: &mut TestAppContext) {
    let (view, state, cx) = open(cx);
    load(cx, &state);
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |v, _| v.rows.len()), 6);
    view.update(cx, |v, cx| v.set_source(Some(Source::Flatpak), cx));
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |v, _| v.rows.len()), 2);
    view.update(cx, |v, cx| v.set_source(Some(Source::AppImage), cx));
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |v, _| v.rows.len()),
        0,
        "origen sin apps"
    );
    view.update(cx, |v, cx| v.set_source(None, cx));
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |v, _| v.rows.len()), 6);
}

#[gpui_kit::test]
fn an_inventory_without_apps_gives_an_empty_list_and_a_zero_subtitle(cx: &mut TestAppContext) {
    cx.update(crate::init);
    cx.executor().allow_parking();
    let state = cx.new(AppState::new);
    state.update(cx, |s, _| {
        s.apps = AppsState::with_inventory(Arc::new(FakeInventory::new(Vec::new())));
    });
    let view_state = state.clone();
    let (view, cx) = cx.add_window_view(move |window, cx| AppsView::new(view_state, window, cx));
    load(cx, &state);
    cx.run_until_parked();
    assert_eq!(
        state.read_with(cx, |s, _| s.apps.apps.as_ref().map(|a| a.len())),
        Some(0)
    );
    assert!(view.read_with(cx, |v, _| v.rows.is_empty()));
    let subtitle = view.read_with(cx, |v, cx| v.subtitle(cx)).unwrap();
    let expected = cx.update(|_, cx| {
        let count = crate::i18n::tr("apps-count", [("n", 0usize.into())], cx);
        format!("{count} · {}", crate::format::size(0, cx))
    });
    assert_eq!(subtitle.as_ref(), expected, "sin «tamaño desconocido»");
}

#[gpui_kit::test]
fn the_subtitle_mentions_unknown_sizes_only_when_there_are_some(cx: &mut TestAppContext) {
    let (view, state, cx) = open(cx);
    load(cx, &state);
    let unknown =
        cx.update(|_, cx| crate::i18n::tr("apps-unknown-size", [("n", 1usize.into())], cx));
    let subtitle = view.read_with(cx, |v, cx| v.subtitle(cx)).unwrap();
    assert!(subtitle.ends_with(unknown.as_ref()), "{subtitle}");
}
