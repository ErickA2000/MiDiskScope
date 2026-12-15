//! Vista Docker con un motor falso: estados, orden, selección y atajos. Nunca se habla con el
//! Docker del equipo.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::{Root, WindowExt as _};
use gpui_kit::{px, AppContext as _, Entity, TestAppContext, VisualTestContext};
use midiskscope_docker::{Availability, ContainerState, LoadError, QuickClean, Target};

use super::quick_clean::quick_clean_key;
use super::table::{sorted, Sort, SortColumn};
use super::*;
use crate::state::{fake_snapshot, DockerState, FakeEngine};

pub(super) struct Env {
    pub(super) view: Entity<DockerView>,
    pub(super) state: Entity<AppState>,
    engine: Arc<FakeEngine>,
}

pub(super) fn open_with(
    cx: &mut TestAppContext,
    result: Result<Snapshot, LoadError>,
) -> (Env, &mut VisualTestContext) {
    cx.update(crate::init);
    cx.executor().allow_parking();
    let engine = Arc::new(FakeEngine::new(result));
    let state = cx.new(AppState::new);
    state.update(cx, |s, _| {
        s.docker = DockerState::with_engine(engine.clone())
    });
    let host = state.clone();
    let slot = Rc::new(RefCell::new(None));
    let sink = slot.clone();
    let (_, vcx) = cx.add_window_view(move |window, cx| {
        let view = cx.new(|cx| DockerView::new(host, cx));
        *sink.borrow_mut() = Some(view.clone());
        Root::new(view, window, cx)
    });
    vcx.simulate_resize(gpui_kit::size(px(1200.), px(800.)));
    let view = slot.borrow_mut().take().unwrap();
    (
        Env {
            view,
            state,
            engine,
        },
        vcx,
    )
}

fn wait(cx: &mut VisualTestContext, state: &Entity<AppState>, done: impl Fn(&AppState) -> bool) {
    for _ in 0..10_000 {
        cx.run_until_parked();
        if state.read_with(cx, |s, _| done(s)) {
            return;
        }
        std::thread::yield_now();
    }
    panic!("la tarea no terminó");
}

pub(super) fn load(env: &Env, cx: &mut VisualTestContext) {
    env.state.update(cx, |s, cx| s.load_docker(cx));
    wait(cx, &env.state, |s| s.docker.loading.is_none());
}

pub(super) fn open_loaded(cx: &mut TestAppContext) -> (Env, &mut VisualTestContext) {
    let (env, cx) = open_with(cx, Ok(fake_snapshot()));
    load(&env, cx);
    (env, cx)
}

fn focus(env: &Env, cx: &mut VisualTestContext) {
    cx.update(|window, cx| env.view.update(cx, |v, cx| v.focus(window, cx)));
}

fn has_dialog(cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| window.has_active_dialog(cx))
}

fn select_tab(env: &Env, tab: Tab, cx: &mut VisualTestContext) {
    env.view.update(cx, |v, cx| {
        v.tab = tab;
        cx.notify();
    });
    cx.run_until_parked();
}

fn selected(env: &Env, cx: &mut VisualTestContext) -> Vec<Target> {
    let plan = env.state.read_with(cx, |s, _| s.docker.selected());
    plan.removals.into_iter().map(|r| r.target).collect()
}

fn sort(column: SortColumn, descending: bool) -> Sort {
    Sort { column, descending }
}

// --- orden ---

fn dated() -> Snapshot {
    let mut snapshot = fake_snapshot();
    for (image, created) in snapshot.images.iter_mut().zip([3, 1, 2]) {
        image.created = created;
    }
    snapshot.volumes[0].created = None;
    snapshot.volumes[1].created = Some(5);
    snapshot
}

#[test]
fn images_sort_by_size_descending_by_default() {
    let snapshot = fake_snapshot();
    assert_eq!(sorted(&snapshot, Tab::Images, Sort::default()), [0, 1, 2]);
    let ascending = sort(SortColumn::Size, false);
    assert_eq!(sorted(&snapshot, Tab::Images, ascending), [2, 1, 0]);
}

#[test]
fn images_sort_by_name_ignoring_case() {
    let mut snapshot = fake_snapshot();
    snapshot.images[1].tags = vec!["Alpine:3".into()];
    let by_name = sort(SortColumn::Name, false);
    // «<none>:<none>» < «alpine» < «node».
    assert_eq!(sorted(&snapshot, Tab::Images, by_name), [2, 1, 0]);
    assert_eq!(
        sorted(&snapshot, Tab::Images, sort(SortColumn::Name, true)),
        [0, 1, 2]
    );
}

#[test]
fn sorting_by_date_puts_the_oldest_where_asked() {
    let snapshot = dated();
    let oldest_first = sort(SortColumn::Created, false);
    assert_eq!(sorted(&snapshot, Tab::Images, oldest_first), [1, 2, 0]);
    let newest_first = sort(SortColumn::Created, true);
    assert_eq!(sorted(&snapshot, Tab::Images, newest_first), [0, 2, 1]);
}

#[test]
fn a_tie_is_broken_by_name_in_both_directions() {
    let snapshot = fake_snapshot();
    for descending in [false, true] {
        let by_date = sort(SortColumn::Created, descending);
        // Mismo día: «<none>» < «node» < «postgres», sea cual sea el sentido.
        assert_eq!(sorted(&snapshot, Tab::Images, by_date), [2, 0, 1]);
    }
}

#[test]
fn volumes_without_date_or_size_count_as_zero() {
    let mut snapshot = dated();
    snapshot.volumes[0].size = None;
    let by_size = sort(SortColumn::Size, true);
    assert_eq!(sorted(&snapshot, Tab::Volumes, by_size), [1, 0]);
    let by_date = sort(SortColumn::Created, false);
    assert_eq!(sorted(&snapshot, Tab::Volumes, by_date), [0, 1]);
}

#[test]
fn containers_and_cache_sort_and_an_empty_tab_gives_no_rows() {
    let snapshot = fake_snapshot();
    assert_eq!(sorted(&snapshot, Tab::Containers, Sort::default()), [1, 0]);
    let by_name = sort(SortColumn::Name, false);
    assert_eq!(sorted(&snapshot, Tab::Containers, by_name), [0, 1]);
    assert_eq!(sorted(&snapshot, Tab::BuildCache, Sort::default()), [0]);
    let empty = Snapshot::default();
    for tab in Tab::ALL {
        assert!(sorted(&empty, tab, Sort::default()).is_empty());
    }
}

#[gpui_kit::test]
fn clicking_a_column_twice_flips_the_direction(cx: &mut TestAppContext) {
    let (env, cx) = open_loaded(cx);
    let at = |env: &Env, cx: &mut VisualTestContext| env.view.read_with(cx, |v, _| v.sort[0]);
    assert_eq!(at(&env, cx), Sort::default());
    env.view.update(cx, |v, cx| v.sort_by(SortColumn::Size, cx));
    assert_eq!(at(&env, cx), sort(SortColumn::Size, false));
    env.view.update(cx, |v, cx| v.sort_by(SortColumn::Name, cx));
    assert_eq!(at(&env, cx), sort(SortColumn::Name, false), "nombre: A-Z");
    env.view
        .update(cx, |v, cx| v.sort_by(SortColumn::Created, cx));
    assert_eq!(
        at(&env, cx),
        sort(SortColumn::Created, true),
        "fecha: nueva"
    );
}

#[gpui_kit::test]
fn each_tab_keeps_its_own_sort(cx: &mut TestAppContext) {
    let (env, cx) = open_loaded(cx);
    env.view.update(cx, |v, cx| v.sort_by(SortColumn::Name, cx));
    select_tab(&env, Tab::Containers, cx);
    env.view.read_with(cx, |v, _| {
        assert_eq!(v.sort[Tab::Images.index()], sort(SortColumn::Name, false));
        assert_eq!(v.sort[Tab::Containers.index()], Sort::default());
    });
}

#[gpui_kit::test]
fn the_rows_follow_the_current_sort_when_painting(cx: &mut TestAppContext) {
    let (env, cx) = open_loaded(cx);
    cx.run_until_parked();
    env.view.read_with(cx, |v, _| assert_eq!(v.rows, [0, 1, 2]));
    env.view.update(cx, |v, cx| v.sort_by(SortColumn::Size, cx));
    cx.run_until_parked();
    env.view.read_with(cx, |v, _| assert_eq!(v.rows, [2, 1, 0]));
}

// --- selección y borrado ---

#[gpui_kit::test]
fn select_all_marks_only_what_can_be_removed_in_the_current_tab(cx: &mut TestAppContext) {
    let (env, cx) = open_loaded(cx);
    env.view.update(cx, |v, cx| v.select_all(cx));
    let image = |id: &str| Target::Image {
        id: id.into(),
        tags: if id == "img-pg" {
            vec!["postgres:16".into()]
        } else {
            Vec::new()
        },
    };
    let mut targets = selected(&env, cx);
    targets.sort_by_key(|t| format!("{t:?}"));
    assert_eq!(
        targets,
        [image("img-none"), image("img-pg")],
        "no la que está en uso"
    );

    select_tab(&env, Tab::Containers, cx);
    env.view.update(cx, |v, cx| v.select_all(cx));
    let plan = env.state.read_with(cx, |s, _| s.docker.selected());
    assert_eq!(plan.removals.len(), 3);
    assert!(plan.removals.iter().any(|r| matches!(
        &r.target,
        Target::Container { id, .. } if id == "old"
    )));
    assert!(!plan.removals.iter().any(|r| matches!(
        &r.target,
        Target::Container { id, .. } if id == "api"
    )));
}

#[gpui_kit::test]
fn select_all_in_volumes_skips_the_ones_in_use(cx: &mut TestAppContext) {
    let (env, cx) = open_loaded(cx);
    select_tab(&env, Tab::Volumes, cx);
    env.view.update(cx, |v, cx| v.select_all(cx));
    assert_eq!(
        selected(&env, cx),
        [Target::Volume {
            name: "scratch".into()
        }]
    );
}

#[gpui_kit::test]
fn select_all_in_the_build_cache_tab_selects_nothing(cx: &mut TestAppContext) {
    let (env, cx) = open_loaded(cx);
    select_tab(&env, Tab::BuildCache, cx);
    env.view.update(cx, |v, cx| v.select_all(cx));
    assert!(selected(&env, cx).is_empty());
}

#[gpui_kit::test]
fn select_all_without_data_does_nothing(cx: &mut TestAppContext) {
    let (env, cx) = open_with(cx, Err(LoadError::Unavailable(Availability::DaemonStopped)));
    load(&env, cx);
    env.view.update(cx, |v, cx| v.select_all(cx));
    assert!(selected(&env, cx).is_empty());
}

#[gpui_kit::test]
fn ctrl_a_selects_everything_removable(cx: &mut TestAppContext) {
    let (env, cx) = open_loaded(cx);
    focus(&env, cx);
    cx.simulate_keystrokes("ctrl-a");
    assert_eq!(selected(&env, cx).len(), 2);
}

#[gpui_kit::test]
fn delete_with_a_selection_opens_the_confirmation(cx: &mut TestAppContext) {
    let (env, cx) = open_loaded(cx);
    focus(&env, cx);
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_keystrokes("delete");
    cx.run_until_parked();
    assert!(has_dialog(cx));
    assert!(
        env.engine.removed.lock().unwrap().is_empty(),
        "solo se pide confirmar"
    );
}

#[gpui_kit::test]
fn delete_without_a_selection_opens_nothing(cx: &mut TestAppContext) {
    let (env, cx) = open_loaded(cx);
    focus(&env, cx);
    cx.simulate_keystrokes("delete");
    cx.run_until_parked();
    assert!(!has_dialog(cx));
}

#[gpui_kit::test]
fn delete_is_ignored_while_something_is_busy(cx: &mut TestAppContext) {
    let (env, cx) = open_loaded(cx);
    focus(&env, cx);
    cx.simulate_keystrokes("ctrl-a");
    env.state.update(cx, |s, cx| {
        s.docker.loading = Some(midiskscope_core::CancelToken::new());
        cx.notify();
    });
    cx.simulate_keystrokes("delete");
    cx.run_until_parked();
    assert!(!has_dialog(cx));
}

// --- estados ---

fn state_of(
    cx: &mut TestAppContext,
    result: Result<Snapshot, LoadError>,
) -> (Env, &mut VisualTestContext) {
    let (env, cx) = open_with(cx, result);
    cx.run_until_parked();
    load(&env, cx);
    cx.simulate_resize(gpui_kit::size(px(1000.), px(700.)));
    (env, cx)
}

#[gpui_kit::test]
fn every_unavailable_state_renders_without_data_or_rows(cx: &mut TestAppContext) {
    for availability in [
        Availability::NotInstalled,
        Availability::DaemonStopped,
        Availability::PermissionDenied,
    ] {
        let (env, cx) = state_of(cx, Err(LoadError::Unavailable(availability)));
        env.state.read_with(cx, |s, _| {
            assert_eq!(s.docker.availability, Some(availability));
            assert!(!s.docker.is_available() && s.docker.snapshot.is_none());
        });
        env.view.read_with(cx, |v, _| assert!(v.rows.is_empty()));
    }
}

#[gpui_kit::test]
fn a_failed_read_without_data_shows_the_error_state(cx: &mut TestAppContext) {
    let (env, cx) = state_of(cx, Err(LoadError::Failed("boom".into())));
    env.state.read_with(cx, |s, _| {
        assert!(s.docker.is_available());
        assert_eq!(s.docker.error.as_deref(), Some("boom"));
        assert!(s.docker.snapshot.is_none());
    });
    env.view.read_with(cx, |v, _| assert!(v.rows.is_empty()));
}

#[gpui_kit::test]
fn with_data_the_table_has_a_row_per_item_in_every_tab(cx: &mut TestAppContext) {
    let (env, cx) = state_of(cx, Ok(fake_snapshot()));
    for (tab, count) in [
        (Tab::Images, 3),
        (Tab::Containers, 2),
        (Tab::Volumes, 2),
        (Tab::BuildCache, 1),
    ] {
        select_tab(&env, tab, cx);
        env.view
            .read_with(cx, |v, _| assert_eq!(v.rows.len(), count));
    }
}

#[gpui_kit::test]
fn a_failed_reload_keeps_the_data_and_shows_the_banner(cx: &mut TestAppContext) {
    let (env, cx) = state_of(cx, Ok(fake_snapshot()));
    *env.engine.result.lock().unwrap() = Err(LoadError::Failed("timeout".into()));
    load(&env, cx);
    cx.run_until_parked();
    env.state.read_with(cx, |s, _| {
        assert!(s.docker.snapshot.is_some());
        assert_eq!(s.docker.error.as_deref(), Some("timeout"));
    });
    env.view.read_with(cx, |v, _| assert_eq!(v.rows.len(), 3));
}

#[gpui_kit::test]
fn an_empty_docker_renders_empty_tabs(cx: &mut TestAppContext) {
    let (env, cx) = state_of(cx, Ok(Snapshot::default()));
    for tab in Tab::ALL {
        select_tab(&env, tab, cx);
        env.view.read_with(cx, |v, _| assert!(v.rows.is_empty()));
    }
}

#[gpui_kit::test]
fn a_stopped_container_state_does_not_change_which_rows_are_listed(cx: &mut TestAppContext) {
    let mut snapshot = fake_snapshot();
    snapshot.containers[0].state = ContainerState::Paused;
    let (env, cx) = state_of(cx, Ok(snapshot));
    select_tab(&env, Tab::Containers, cx);
    env.view.update(cx, |v, cx| v.select_all(cx));
    assert_eq!(
        selected(&env, cx).len(),
        1,
        "un contenedor en pausa no se borra"
    );
}

// --- piezas sueltas ---

#[gpui_kit::test]
fn every_quick_clean_has_a_translated_label(cx: &mut TestAppContext) {
    cx.update(crate::init);
    cx.update(|cx| {
        for clean in QuickClean::ALL {
            let key = quick_clean_key(clean);
            assert_ne!(t(key, cx), key, "{key}");
        }
    });
}

#[test]
fn the_group_command_is_a_command_for_the_current_system() {
    let command = states::group_command();
    assert!(command.contains(if cfg!(windows) {
        "docker-users"
    } else {
        "docker"
    }));
    assert!(states::INSTALL_URL.starts_with("https://"));
}
