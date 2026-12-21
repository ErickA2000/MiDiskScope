//! Shell con Docker: insignia de la barra lateral, carga al entrar, Ctrl+R, atajos globales y
//! avisos. El motor es siempre el falso.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::Root;
use gpui_kit::{px, Entity, TestAppContext, VisualTestContext};
use midiskscope_docker::{DockerReport, LoadError, Removal, Snapshot, Target};

use super::*;
use crate::state::{fake_snapshot, DockerState, FakeEngine};

fn open_with(
    cx: &mut TestAppContext,
    result: Result<Snapshot, LoadError>,
) -> (Entity<Shell>, Arc<FakeEngine>, &mut VisualTestContext) {
    cx.update(crate::init);
    cx.executor().allow_parking();
    let engine = Arc::new(FakeEngine::new(result));
    let slot = Rc::new(RefCell::new(None));
    let sink = slot.clone();
    let docker_engine = engine.clone();
    let (_, vcx) = cx.add_window_view(move |window, cx| {
        let shell = cx.new(|cx| Shell::new(window, cx));
        shell.read(cx).state.clone().update(cx, |state, cx| {
            state.docker = DockerState::with_engine(docker_engine);
            state.detect_docker(cx);
        });
        *sink.borrow_mut() = Some(shell.clone());
        // Los avisos y diálogos necesitan `Root`.
        Root::new(shell, window, cx)
    });
    vcx.simulate_resize(gpui_kit::size(px(1280.), px(800.)));
    let shell = slot.borrow_mut().take().unwrap();
    (shell, engine, vcx)
}

fn open(
    cx: &mut TestAppContext,
    result: Result<Snapshot, LoadError>,
) -> (Entity<Shell>, Arc<FakeEngine>, &mut VisualTestContext) {
    let (shell, engine, cx) = open_with(cx, result);
    settle(&shell, cx);
    (shell, engine, cx)
}

fn settle(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    let state = shell.read_with(cx, |s, _| s.state.clone());
    wait(cx, &state, |s| s.docker.availability.is_some());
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

fn state_of(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Entity<AppState> {
    shell.read_with(cx, |s, _| s.state.clone())
}

fn badge(shell: &Entity<Shell>, view: View, cx: &mut VisualTestContext) -> Option<String> {
    shell.update(cx, |shell, cx| {
        let item = shell.nav_item(view, cx);
        item.badge_text().map(|text| text.to_string())
    })
}

fn unavailable_text(cx: &mut VisualTestContext) -> String {
    cx.update(|_, cx| t("nav-unavailable", cx).to_string())
}

fn removal(name: &str) -> Removal {
    Removal {
        target: Target::Volume { name: name.into() },
        size: 10,
    }
}

#[gpui_kit::test]
fn the_badge_shows_when_docker_is_not_installed_and_only_on_docker(cx: &mut TestAppContext) {
    let (shell, _, cx) = open(cx, Err(LoadError::Unavailable(Availability::NotInstalled)));
    let expected = unavailable_text(cx);
    assert_eq!(badge(&shell, View::Docker, cx), Some(expected));
    // Node tiene su propia insignia (en los tests no hay node, npm ni pnpm).
    let others = View::ALL
        .into_iter()
        .filter(|v| !matches!(v, View::Docker | View::Node));
    for view in others {
        assert_eq!(badge(&shell, view, cx), None, "{view:?}");
    }
}

#[gpui_kit::test]
fn the_badge_shows_for_a_stopped_daemon_and_for_missing_permissions(cx: &mut TestAppContext) {
    for availability in [Availability::DaemonStopped, Availability::PermissionDenied] {
        let (shell, _, cx) = open(cx, Err(LoadError::Unavailable(availability)));
        assert!(
            badge(&shell, View::Docker, cx).is_some(),
            "{availability:?}"
        );
    }
}

#[gpui_kit::test]
fn there_is_no_badge_when_docker_is_available(cx: &mut TestAppContext) {
    let (shell, _, cx) = open(cx, Ok(fake_snapshot()));
    assert_eq!(
        shell.read_with(cx, |s, _| s.docker_availability),
        Some(Availability::Available)
    );
    assert_eq!(badge(&shell, View::Docker, cx), None);
}

#[gpui_kit::test]
fn there_is_no_badge_before_docker_is_checked(cx: &mut TestAppContext) {
    let (shell, _, cx) = open_with(cx, Err(LoadError::Unavailable(Availability::NotInstalled)));
    state_of(&shell, cx).update(cx, |s, _| s.docker.availability = None);
    shell.update(cx, |s, _| s.docker_availability = None);
    assert_eq!(badge(&shell, View::Docker, cx), None);
}

#[gpui_kit::test]
fn the_badge_follows_the_availability_when_it_changes(cx: &mut TestAppContext) {
    let (shell, engine, cx) = open(cx, Err(LoadError::Unavailable(Availability::DaemonStopped)));
    assert!(badge(&shell, View::Docker, cx).is_some());

    *engine.result.lock().unwrap() = Ok(fake_snapshot());
    let state = state_of(&shell, cx);
    state.update(cx, |s, cx| s.load_docker(cx));
    wait(cx, &state, |s| s.docker.snapshot.is_some());
    assert_eq!(badge(&shell, View::Docker, cx), None);

    *engine.result.lock().unwrap() = Err(LoadError::Unavailable(Availability::DaemonStopped));
    state.update(cx, |s, cx| s.load_docker(cx));
    wait(cx, &state, |s| s.docker.snapshot.is_none());
    assert!(badge(&shell, View::Docker, cx).is_some());
    assert_eq!(
        shell.read_with(cx, |s, _| s.docker_availability),
        Some(Availability::DaemonStopped)
    );
}

#[gpui_kit::test]
fn entering_docker_loads_it_once(cx: &mut TestAppContext) {
    let (shell, engine, cx) = open(cx, Ok(fake_snapshot()));
    let state = state_of(&shell, cx);
    state.read_with(cx, |s, _| {
        assert!(s.docker.snapshot.is_none(), "al abrir no se lee")
    });

    cx.simulate_keystrokes("ctrl-5");
    assert_eq!(shell.read_with(cx, |s, _| s.active), View::Docker);
    wait(cx, &state, |s| s.docker.snapshot.is_some());
    let at = state.read_with(cx, |s, _| s.docker.loaded_at);

    // Quitar algo del motor no cambia nada mientras no se recargue.
    engine
        .result
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .images
        .clear();
    cx.simulate_keystrokes("ctrl-1 ctrl-5");
    cx.run_until_parked();
    state.read_with(cx, |s, _| {
        assert_eq!(s.docker.loaded_at, at);
        assert_eq!(s.docker.snapshot.as_ref().unwrap().images.len(), 3);
    });
}

#[gpui_kit::test]
fn ctrl_r_in_docker_reloads_without_scanning(cx: &mut TestAppContext) {
    let (shell, engine, cx) = open(cx, Ok(fake_snapshot()));
    let state = state_of(&shell, cx);
    cx.simulate_keystrokes("ctrl-5");
    wait(cx, &state, |s| s.docker.snapshot.is_some());

    engine
        .result
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .images
        .clear();
    cx.simulate_keystrokes("ctrl-r");
    wait(cx, &state, |s| {
        s.docker.loading.is_none()
            && s.docker
                .snapshot
                .as_ref()
                .is_some_and(|s| s.images.is_empty())
    });
    state.read_with(cx, |s, _| assert!(s.scan.is_none()));
}

#[gpui_kit::test]
fn global_shortcuts_work_from_docker_in_every_state(cx: &mut TestAppContext) {
    let results: [Result<Snapshot, LoadError>; 5] = [
        Ok(fake_snapshot()),
        Err(LoadError::Unavailable(Availability::NotInstalled)),
        Err(LoadError::Unavailable(Availability::DaemonStopped)),
        Err(LoadError::Unavailable(Availability::PermissionDenied)),
        Err(LoadError::Failed("boom".into())),
    ];
    for result in results {
        let label = format!("{result:?}");
        let (shell, _, cx) = open(cx, result);
        let state = state_of(&shell, cx);
        cx.simulate_keystrokes("ctrl-5");
        wait(cx, &state, |s| {
            s.docker.loading.is_none() && s.docker.availability.is_some()
        });
        cx.simulate_keystrokes("ctrl-b");
        assert!(shell.read_with(cx, |s, _| s.collapsed), "ctrl-b en {label}");
        cx.simulate_keystrokes("ctrl-3");
        assert_eq!(shell.read_with(cx, |s, _| s.active), View::Clean, "{label}");
        cx.simulate_keystrokes("ctrl-5 ctrl-1");
        assert_eq!(
            shell.read_with(cx, |s, _| s.active),
            View::Summary,
            "{label}"
        );
    }
}

#[gpui_kit::test]
fn a_removal_report_raises_the_notifications(cx: &mut TestAppContext) {
    let (shell, _, cx) = open(cx, Ok(fake_snapshot()));
    let state = state_of(&shell, cx);
    let report = DockerReport {
        removed: vec![removal("a")],
        failed: vec![(removal("b"), "conflict".into())],
        cancelled: vec![removal("c")],
        freed: 10,
    };
    state.update(cx, |_, cx| cx.emit(StateEvent::DockerRemoved(report)));
    cx.run_until_parked();
    assert_eq!(shell.read_with(cx, |s, _| s.active), View::Summary);
}
