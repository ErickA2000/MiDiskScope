//! Docker en `AppState`, siempre con un motor falso.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::{Entity, TestAppContext};
use midiskscope_docker::QuickClean;

use super::fake::{snapshot, FakeEngine};
use super::*;

mod host;
mod vdisks;

fn new_state(cx: &mut TestAppContext, engine: Arc<FakeEngine>) -> Entity<AppState> {
    cx.executor().allow_parking();
    let state = cx.new(AppState::new);
    cx.run_until_parked();
    state.update(cx, |s, _| s.docker = DockerState::with_engine(engine));
    state
}

fn wait_until(cx: &mut TestAppContext, state: &Entity<AppState>, done: impl Fn(&AppState) -> bool) {
    for _ in 0..10_000 {
        cx.run_until_parked();
        if state.read_with(cx, |s, _| done(s)) {
            return;
        }
        std::thread::yield_now();
    }
    panic!("la tarea no terminó");
}

fn load(cx: &mut TestAppContext, state: &Entity<AppState>) {
    state.update(cx, |s, cx| s.load_docker(cx));
    wait_until(cx, state, |s| s.docker.loading.is_none());
}

fn image(id: &str) -> Target {
    Target::Image {
        id: id.into(),
        tags: Vec::new(),
    }
}

#[gpui_kit::test]
fn without_docker_in_tests_it_is_not_installed(cx: &mut TestAppContext) {
    let state = cx.new(AppState::new);
    cx.run_until_parked();
    let availability = state.read_with(cx, |s, _| s.docker.availability);
    assert_eq!(availability, Some(Availability::NotInstalled));
}

#[gpui_kit::test]
fn loading_keeps_the_snapshot(cx: &mut TestAppContext) {
    let state = new_state(cx, Arc::new(FakeEngine::new(Ok(snapshot()))));
    load(cx, &state);
    state.read_with(cx, |s, _| {
        assert!(s.docker.is_available());
        assert_eq!(s.docker.snapshot.as_ref().unwrap().images.len(), 3);
        assert!(s.docker.loaded_at.is_some());
    });
}

#[gpui_kit::test]
fn an_unavailable_daemon_clears_the_data(cx: &mut TestAppContext) {
    let engine = Arc::new(FakeEngine::new(Ok(snapshot())));
    let state = new_state(cx, engine.clone());
    load(cx, &state);
    *engine.result.lock().unwrap() = Err(LoadError::Unavailable(Availability::DaemonStopped));
    load(cx, &state);
    state.read_with(cx, |s, _| {
        assert_eq!(s.docker.availability, Some(Availability::DaemonStopped));
        assert!(s.docker.snapshot.is_none());
    });
}

#[gpui_kit::test]
fn what_is_in_use_cannot_be_selected(cx: &mut TestAppContext) {
    let state = new_state(cx, Arc::new(FakeEngine::new(Ok(snapshot()))));
    load(cx, &state);
    state.update(cx, |s, cx| {
        s.set_all_docker_selected(vec![image("img-node"), image("img-pg")], true, cx);
    });
    state.read_with(cx, |s, _| {
        assert!(!s.docker.is_selected(&image("img-node")));
        let plan = s.docker.selected();
        assert_eq!(plan.removals.len(), 1);
        assert_eq!(plan.total_size(), 40);
    });
}

#[gpui_kit::test]
fn removing_frees_space_reloads_and_reports(cx: &mut TestAppContext) {
    let engine = Arc::new(FakeEngine::new(Ok(snapshot())));
    let state = new_state(cx, engine.clone());
    load(cx, &state);
    let reports = Rc::new(RefCell::new(Vec::new()));
    let sink = reports.clone();
    cx.update(|cx| {
        cx.subscribe(&state, move |_, event: &StateEvent, _| {
            if let StateEvent::DockerRemoved(report) = event {
                sink.borrow_mut().push(report.clone());
            }
        })
        .detach();
    });

    let plan = state.read_with(cx, |s, _| {
        DockerPlan::quick(
            s.docker.snapshot.as_ref().unwrap(),
            QuickClean::UnusedImages,
        )
    });
    state.update(cx, |s, cx| s.remove_docker(plan, cx));
    wait_until(cx, &state, |s| {
        s.docker.removing.is_none() && s.docker.loading.is_none()
    });

    assert_eq!(engine.removed.lock().unwrap().len(), 2);
    assert_eq!(reports.borrow().len(), 1);
    state.read_with(cx, |s, _| {
        assert_eq!(s.freed, 70);
        assert_eq!(s.docker.snapshot.as_ref().unwrap().images.len(), 1);
    });
}

fn pg() -> Target {
    Target::Image {
        id: "img-pg".into(),
        tags: vec!["postgres:16".into()],
    }
}

fn volume(name: &str) -> Target {
    Target::Volume { name: name.into() }
}

fn collect_reports(
    cx: &mut TestAppContext,
    state: &Entity<AppState>,
) -> Rc<RefCell<Vec<midiskscope_docker::DockerReport>>> {
    let reports = Rc::new(RefCell::new(Vec::new()));
    let sink = reports.clone();
    cx.update(|cx| {
        cx.subscribe(state, move |_, event: &StateEvent, _| {
            if let StateEvent::DockerRemoved(report) = event {
                sink.borrow_mut().push(report.clone());
            }
        })
        .detach();
    });
    reports
}

fn unused_images(state: &Entity<AppState>, cx: &mut TestAppContext) -> DockerPlan {
    state.read_with(cx, |s, _| {
        DockerPlan::quick(
            s.docker.snapshot.as_ref().unwrap(),
            QuickClean::UnusedImages,
        )
    })
}

#[gpui_kit::test]
fn cancelling_a_removal_skips_everything_not_yet_tried(cx: &mut TestAppContext) {
    let engine = Arc::new(FakeEngine::new(Ok(snapshot())));
    let state = new_state(cx, engine.clone());
    load(cx, &state);
    let reports = collect_reports(cx, &state);
    let plan = unused_images(&state, cx);
    state.update(cx, |s, cx| {
        s.remove_docker(plan, cx);
        // El trabajo aún no ha empezado: se cancela antes de borrar nada.
        s.docker.removing.as_ref().unwrap().cancel();
    });
    wait_until(cx, &state, |s| {
        s.docker.removing.is_none() && s.docker.loading.is_none()
    });
    assert!(engine.removed.lock().unwrap().is_empty());
    let reports = reports.borrow();
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].cancelled.len(), 2);
    assert!(reports[0].removed.is_empty());
    state.read_with(cx, |s, _| {
        assert_eq!(s.freed, 0);
        assert_eq!(s.docker.snapshot.as_ref().unwrap().images.len(), 3);
    });
}

#[gpui_kit::test]
fn removing_shows_progress_and_blocks_a_second_removal(cx: &mut TestAppContext) {
    let engine = Arc::new(FakeEngine::new(Ok(snapshot())));
    let state = new_state(cx, engine.clone());
    load(cx, &state);
    let plan = unused_images(&state, cx);
    state.update(cx, |s, cx| {
        s.remove_docker(plan.clone(), cx);
        let removing = s.docker.removing.as_ref().unwrap();
        assert_eq!((removing.done, removing.total), (0, 2));
        assert!(!s.can_remove_docker());
        // Un segundo borrado y una lectura se ignoran mientras se borra.
        s.remove_docker(plan, cx);
        s.load_docker(cx);
        assert!(s.docker.loading.is_none());
    });
    wait_until(cx, &state, |s| {
        s.docker.removing.is_none() && s.docker.loading.is_none()
    });
    assert_eq!(engine.removed.lock().unwrap().len(), 2);
    state.read_with(cx, |s, _| assert!(s.can_remove_docker()));
}

#[gpui_kit::test]
fn an_empty_plan_removes_nothing(cx: &mut TestAppContext) {
    let engine = Arc::new(FakeEngine::new(Ok(snapshot())));
    let state = new_state(cx, engine.clone());
    load(cx, &state);
    let reports = collect_reports(cx, &state);
    state.update(cx, |s, cx| s.remove_docker(DockerPlan::default(), cx));
    cx.run_until_parked();
    state.read_with(cx, |s, _| assert!(s.docker.removing.is_none()));
    assert!(reports.borrow().is_empty());
}

#[gpui_kit::test]
fn a_selection_drops_what_disappeared_after_reloading(cx: &mut TestAppContext) {
    let engine = Arc::new(FakeEngine::new(Ok(snapshot())));
    let state = new_state(cx, engine.clone());
    load(cx, &state);
    state.update(cx, |s, cx| {
        s.set_all_docker_selected(vec![pg(), image("img-none")], true, cx);
    });
    state.read_with(cx, |s, _| assert_eq!(s.docker.selected().removals.len(), 2));

    engine
        .result
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .images
        .retain(|image| image.id != "img-pg");
    load(cx, &state);
    state.read_with(cx, |s, _| {
        assert!(!s.docker.is_selected(&pg()));
        assert!(s.docker.is_selected(&image("img-none")));
        assert_eq!(s.docker.selected().removals.len(), 1);
    });
}

#[gpui_kit::test]
fn a_selection_drops_what_becomes_in_use_after_reloading(cx: &mut TestAppContext) {
    let engine = Arc::new(FakeEngine::new(Ok(snapshot())));
    let state = new_state(cx, engine.clone());
    load(cx, &state);
    state.update(cx, |s, cx| {
        s.set_all_docker_selected(vec![pg(), volume("scratch")], true, cx);
    });
    {
        let mut result = engine.result.lock().unwrap();
        let snapshot = result.as_mut().unwrap();
        snapshot.images[1].used_by = vec!["new".into()];
        snapshot.volumes[1].links = Some(1);
    }
    load(cx, &state);
    state.read_with(cx, |s, _| {
        assert!(!s.docker.is_selected(&pg()));
        assert!(!s.docker.is_selected(&volume("scratch")));
        assert!(s.docker.selected().is_empty());
    });
}

#[gpui_kit::test]
fn an_unavailable_daemon_clears_the_selection(cx: &mut TestAppContext) {
    let engine = Arc::new(FakeEngine::new(Ok(snapshot())));
    let state = new_state(cx, engine.clone());
    load(cx, &state);
    state.update(cx, |s, cx| s.set_docker_selected(pg(), true, cx));
    *engine.result.lock().unwrap() = Err(LoadError::Unavailable(Availability::PermissionDenied));
    load(cx, &state);
    state.read_with(cx, |s, _| {
        assert!(!s.docker.is_selected(&pg()));
        assert_eq!(s.docker.availability, Some(Availability::PermissionDenied));
    });
}

#[gpui_kit::test]
fn a_failed_read_keeps_the_previous_snapshot_and_selection(cx: &mut TestAppContext) {
    let engine = Arc::new(FakeEngine::new(Ok(snapshot())));
    let state = new_state(cx, engine.clone());
    load(cx, &state);
    state.update(cx, |s, cx| s.set_docker_selected(pg(), true, cx));
    let loaded_at = state.read_with(cx, |s, _| s.docker.loaded_at);

    *engine.result.lock().unwrap() = Err(LoadError::Failed("timeout".into()));
    load(cx, &state);
    state.read_with(cx, |s, _| {
        assert!(s.docker.is_available());
        assert_eq!(s.docker.error.as_deref(), Some("timeout"));
        assert_eq!(s.docker.snapshot.as_ref().unwrap().images.len(), 3);
        assert!(s.docker.is_selected(&pg()));
        assert_eq!(s.docker.loaded_at, loaded_at, "la fecha es la de los datos");
    });

    *engine.result.lock().unwrap() = Ok(snapshot());
    load(cx, &state);
    state.read_with(cx, |s, _| assert!(s.docker.error.is_none()));
}

#[gpui_kit::test]
fn a_failed_first_read_leaves_docker_available_without_data(cx: &mut TestAppContext) {
    let engine = Arc::new(FakeEngine::new(Err(LoadError::Failed("boom".into()))));
    let state = new_state(cx, engine);
    load(cx, &state);
    state.read_with(cx, |s, _| {
        assert_eq!(s.docker.availability, Some(Availability::Available));
        assert!(s.docker.snapshot.is_none() && s.docker.loaded_at.is_none());
        assert_eq!(s.docker.error.as_deref(), Some("boom"));
    });
}

#[gpui_kit::test]
fn build_cache_and_unknown_items_cannot_be_selected(cx: &mut TestAppContext) {
    let state = new_state(cx, Arc::new(FakeEngine::new(Ok(snapshot()))));
    load(cx, &state);
    state.update(cx, |s, cx| {
        s.set_all_docker_selected(
            vec![
                Target::BuildCache,
                volume("db"),
                volume("missing"),
                Target::Container {
                    id: "api".into(),
                    name: "api".into(),
                },
            ],
            true,
            cx,
        );
    });
    state.read_with(cx, |s, _| assert!(s.docker.selected().is_empty()));
}

#[gpui_kit::test]
fn selecting_without_a_snapshot_does_nothing(cx: &mut TestAppContext) {
    let state = new_state(cx, Arc::new(FakeEngine::new(Ok(snapshot()))));
    state.update(cx, |s, cx| s.set_docker_selected(pg(), true, cx));
    state.read_with(cx, |s, _| assert!(!s.docker.is_selected(&pg())));
}

#[gpui_kit::test]
fn deselecting_removes_only_the_given_items(cx: &mut TestAppContext) {
    let state = new_state(cx, Arc::new(FakeEngine::new(Ok(snapshot()))));
    load(cx, &state);
    state.update(cx, |s, cx| {
        s.set_all_docker_selected(vec![pg(), image("img-none")], true, cx);
        s.set_docker_selected(pg(), false, cx);
    });
    state.read_with(cx, |s, _| {
        assert!(!s.docker.is_selected(&pg()));
        assert!(s.docker.is_selected(&image("img-none")));
    });
    state.update(cx, |s, cx| {
        s.set_all_docker_selected(vec![image("img-none")], false, cx)
    });
    state.read_with(cx, |s, _| assert!(s.docker.selected().is_empty()));
}

#[gpui_kit::test]
fn detect_docker_reads_the_availability_of_the_engine(cx: &mut TestAppContext) {
    for availability in [
        Availability::NotInstalled,
        Availability::DaemonStopped,
        Availability::PermissionDenied,
    ] {
        let engine = Arc::new(FakeEngine::new(Err(LoadError::Unavailable(availability))));
        let state = new_state(cx, engine);
        state.update(cx, |s, cx| s.detect_docker(cx));
        wait_until(cx, &state, |s| s.docker.availability.is_some());
        let found = state.read_with(cx, |s, _| s.docker.availability);
        assert_eq!(found, Some(availability));
    }
    let state = new_state(cx, Arc::new(FakeEngine::new(Ok(snapshot()))));
    state.update(cx, |s, cx| s.detect_docker(cx));
    wait_until(cx, &state, |s| s.docker.availability.is_some());
    state.read_with(cx, |s, _| {
        assert!(s.docker.is_available());
        assert!(s.docker.snapshot.is_none(), "detectar no lee los datos");
    });
}

#[gpui_kit::test]
fn detect_docker_does_not_override_a_full_read(cx: &mut TestAppContext) {
    let engine = Arc::new(FakeEngine::new(Ok(snapshot())));
    let state = new_state(cx, engine.clone());
    load(cx, &state);
    *engine.result.lock().unwrap() = Err(LoadError::Unavailable(Availability::DaemonStopped));
    state.update(cx, |s, cx| s.detect_docker(cx));
    cx.run_until_parked();
    state.read_with(cx, |s, _| assert!(s.docker.is_available()));
}

#[gpui_kit::test]
fn detect_docker_does_not_override_a_read_in_progress(cx: &mut TestAppContext) {
    let state = new_state(cx, Arc::new(FakeEngine::new(Ok(snapshot()))));
    state.update(cx, |s, cx| {
        s.docker.loading = Some(midiskscope_core::CancelToken::new());
        s.detect_docker(cx);
    });
    cx.run_until_parked();
    state.read_with(cx, |s, _| assert_eq!(s.docker.availability, None));
}

#[gpui_kit::test]
fn a_cancelled_read_is_discarded(cx: &mut TestAppContext) {
    let state = new_state(cx, Arc::new(FakeEngine::new(Ok(snapshot()))));
    state.update(cx, |s, cx| {
        s.load_docker(cx);
        s.docker.loading.as_ref().unwrap().cancel();
    });
    wait_until(cx, &state, |s| s.docker.loading.is_none());
    state.read_with(cx, |s, _| {
        assert!(s.docker.snapshot.is_none() && s.docker.loaded_at.is_none());
    });
}

#[gpui_kit::test]
fn a_second_load_while_loading_is_ignored(cx: &mut TestAppContext) {
    let state = new_state(cx, Arc::new(FakeEngine::new(Ok(snapshot()))));
    state.update(cx, |s, cx| {
        s.load_docker(cx);
        let first = s.docker.loading.clone().unwrap();
        s.load_docker(cx);
        assert!(!first.is_cancelled());
    });
    wait_until(cx, &state, |s| s.docker.loading.is_none());
    state.read_with(cx, |s, _| assert!(s.docker.snapshot.is_some()));
}
