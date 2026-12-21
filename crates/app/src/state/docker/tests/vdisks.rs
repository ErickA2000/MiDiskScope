//! Discos virtuales de Docker Desktop y WSL (E6): se leen con el motor falso, nunca del equipo.

use midiskscope_docker::{VirtualDisk, VirtualDiskKind};

use super::*;

fn disk(kind: VirtualDiskKind, path: &str, size: u64) -> VirtualDisk {
    VirtualDisk {
        kind,
        path: path.into(),
        size,
    }
}

fn engine_with(disks: Vec<VirtualDisk>) -> Arc<FakeEngine> {
    let engine = FakeEngine::new(Ok(snapshot()));
    *engine.disks.lock().unwrap() = disks;
    Arc::new(engine)
}

fn disks_of(cx: &mut TestAppContext, state: &Entity<AppState>) -> Vec<VirtualDisk> {
    state.read_with(cx, |s, _| s.docker.virtual_disks.clone())
}

#[gpui_kit::test]
fn there_are_no_virtual_disks_before_the_first_read(cx: &mut TestAppContext) {
    let state = new_state(
        cx,
        engine_with(vec![disk(VirtualDiskKind::Wsl, "a.vhdx", 5)]),
    );
    assert!(disks_of(cx, &state).is_empty());
}

#[gpui_kit::test]
fn loading_reads_the_virtual_disks_with_the_snapshot(cx: &mut TestAppContext) {
    let disks = vec![
        disk(VirtualDiskKind::DockerDesktop, "docker_data.vhdx", 900),
        disk(VirtualDiskKind::Wsl, "ext4.vhdx", 100),
    ];
    let state = new_state(cx, engine_with(disks.clone()));
    load(cx, &state);
    assert_eq!(disks_of(cx, &state), disks);
    assert!(state.read_with(cx, |s, _| s.docker.snapshot.is_some()));
}

#[gpui_kit::test]
fn an_engine_without_virtual_disks_leaves_the_list_empty(cx: &mut TestAppContext) {
    let state = new_state(cx, engine_with(Vec::new()));
    load(cx, &state);
    assert!(disks_of(cx, &state).is_empty());
}

#[gpui_kit::test]
fn the_disks_are_read_even_when_the_daemon_is_stopped(cx: &mut TestAppContext) {
    // Con Docker parado es justo cuando se pueden compactar.
    let engine = FakeEngine::new(Err(LoadError::Unavailable(Availability::DaemonStopped)));
    *engine.disks.lock().unwrap() = vec![disk(VirtualDiskKind::Wsl, "ext4.vhdx", 42)];
    let state = new_state(cx, Arc::new(engine));
    load(cx, &state);
    assert_eq!(disks_of(cx, &state).len(), 1);
    assert!(state.read_with(cx, |s, _| s.docker.snapshot.is_none()));
}

#[gpui_kit::test]
fn a_new_read_replaces_the_disks(cx: &mut TestAppContext) {
    let engine = engine_with(vec![disk(VirtualDiskKind::Wsl, "old.vhdx", 1)]);
    let state = new_state(cx, engine.clone());
    load(cx, &state);
    *engine.disks.lock().unwrap() = vec![disk(VirtualDiskKind::Wsl, "new.vhdx", 2)];
    load(cx, &state);
    assert_eq!(
        disks_of(cx, &state),
        [disk(VirtualDiskKind::Wsl, "new.vhdx", 2)]
    );
    *engine.disks.lock().unwrap() = Vec::new();
    load(cx, &state);
    assert!(disks_of(cx, &state).is_empty());
}
