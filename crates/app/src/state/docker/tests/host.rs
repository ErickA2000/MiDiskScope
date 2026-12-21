//! Cambiar la dirección de Docker de los ajustes. El motor sigue siendo el falso y los ajustes
//! solo viven en memoria o en un `TempDir`.

use tempfile::TempDir;

use super::*;

fn saved_host(cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| Settings::get(cx).docker_host)
}

#[gpui_kit::test]
fn the_host_is_trimmed_and_saved(cx: &mut TestAppContext) {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("settings.json");
    cx.update(|cx| crate::settings::init_with_file(file.clone(), cx));
    let state = new_state(cx, Arc::new(FakeEngine::new(Ok(snapshot()))));

    state.update(cx, |s, cx| {
        s.set_docker_host(Some("  tcp://10.0.0.2:2375 \n".into()), cx)
    });
    assert_eq!(saved_host(cx).as_deref(), Some("tcp://10.0.0.2:2375"));
    assert_eq!(
        Settings::load(&file).docker_host.as_deref(),
        Some("tcp://10.0.0.2:2375")
    );
}

#[gpui_kit::test]
fn an_empty_host_goes_back_to_the_cli_one(cx: &mut TestAppContext) {
    let state = new_state(cx, Arc::new(FakeEngine::new(Ok(snapshot()))));
    state.update(cx, |s, cx| {
        s.set_docker_host(Some("/tmp/d.sock".into()), cx)
    });
    assert_eq!(saved_host(cx).as_deref(), Some("/tmp/d.sock"));
    state.update(cx, |s, cx| s.set_docker_host(Some("   ".into()), cx));
    assert_eq!(saved_host(cx), None);
    state.update(cx, |s, cx| {
        s.set_docker_host(Some("/tmp/d.sock".into()), cx)
    });
    state.update(cx, |s, cx| s.set_docker_host(None, cx));
    assert_eq!(saved_host(cx), None);
}

#[gpui_kit::test]
fn an_unchanged_host_keeps_what_was_read(cx: &mut TestAppContext) {
    let state = new_state(cx, Arc::new(FakeEngine::new(Ok(snapshot()))));
    load(cx, &state);
    // Los ajustes empiezan sin dirección: vacía o en blanco no cambia nada.
    for host in [None, Some(String::new()), Some("  ".into())] {
        state.update(cx, |s, cx| s.set_docker_host(host, cx));
    }
    state.read_with(cx, |s, _| {
        assert!(s.docker.snapshot.is_some());
        assert!(s.docker.loaded_at.is_some());
    });

    state.update(cx, |s, cx| {
        s.set_docker_host(Some("/tmp/d.sock".into()), cx)
    });
    cx.run_until_parked();
    state.update(cx, |s, cx| s.load_docker(cx));
    wait_until(cx, &state, |s| s.docker.loading.is_none());
    // La misma dirección, con espacios de más, tampoco olvida nada.
    state.update(cx, |s, cx| {
        s.set_docker_host(Some(" /tmp/d.sock ".into()), cx)
    });
    state.read_with(cx, |s, _| assert!(s.docker.snapshot.is_some()));
}

#[gpui_kit::test]
fn a_new_host_forgets_what_was_read_and_checks_docker_again(cx: &mut TestAppContext) {
    let state = new_state(cx, Arc::new(FakeEngine::new(Ok(snapshot()))));
    load(cx, &state);
    state.update(cx, |s, cx| {
        s.set_docker_selected(pg(), true, cx);
        s.docker.error = Some("viejo".into());
        s.docker.loading = Some(CancelToken::new());
    });
    let loading = state.read_with(cx, |s, _| s.docker.loading.clone().unwrap());

    state.update(cx, |s, cx| {
        s.set_docker_host(Some("/tmp/d.sock".into()), cx)
    });
    state.read_with(cx, |s, _| {
        assert!(s.docker.snapshot.is_none());
        assert!(s.docker.loaded_at.is_none());
        assert!(s.docker.error.is_none());
        assert!(s.docker.loading.is_none());
        assert!(s.docker.availability.is_none());
        assert!(!s.docker.is_selected(&pg()));
    });
    assert!(loading.is_cancelled());

    wait_until(cx, &state, |s| s.docker.availability.is_some());
    state.read_with(cx, |s, _| assert!(s.docker.is_available()));
}
