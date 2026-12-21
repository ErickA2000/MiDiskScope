//! «Disco virtual» (E6) y el nombre del motor en el subtítulo. Motor falso: nunca se habla con
//! el Docker ni con el Podman del equipo.

use gpui_kit::{TestAppContext, VisualTestContext};
use midiskscope_docker::{Daemon, VirtualDiskKind};

use super::super::tests::{load, open_loaded, open_with};
use super::*;
use crate::i18n::{set_language, Language};
use crate::state::fake_snapshot;

const GIB: u64 = 1024 * 1024 * 1024;

fn disk(kind: VirtualDiskKind, size: u64) -> VirtualDisk {
    VirtualDisk {
        kind,
        path: "C:/Users/yo/AppData/Local/Docker/wsl/disk/docker_data.vhdx".into(),
        size,
    }
}

#[gpui_kit::test]
fn there_is_no_button_without_virtual_disks(cx: &mut TestAppContext) {
    cx.update(crate::init);
    assert!(cx.update(|cx| vdisk_button(&[], cx).is_none()));
}

#[gpui_kit::test]
fn there_is_a_button_with_one_or_more_virtual_disks(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let one = [disk(VirtualDiskKind::DockerDesktop, GIB)];
    let two = [one[0].clone(), disk(VirtualDiskKind::Wsl, 2 * GIB)];
    assert!(cx.update(|cx| vdisk_button(&one, cx).is_some()));
    assert!(cx.update(|cx| vdisk_button(&two, cx).is_some()));
}

#[gpui_kit::test]
fn every_text_of_the_popover_is_translated(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let keys = [
        "docker-vdisk",
        "docker-vdisk-title",
        "docker-vdisk-note",
        "docker-vdisk-docker",
        "docker-vdisk-wsl",
        "docker-vdisk-home",
    ];
    for key in keys {
        let text = cx.update(|cx| t(key, cx));
        assert_ne!(text.as_ref(), key, "falta la clave {key}");
    }
}

#[gpui_kit::test]
fn the_view_renders_with_and_without_virtual_disks(cx: &mut TestAppContext) {
    let (env, cx) = open_loaded(cx);
    env.state.update(cx, |s, cx| {
        s.docker.virtual_disks = vec![disk(VirtualDiskKind::Wsl, GIB)];
        cx.notify();
    });
    cx.run_until_parked();
    env.state.update(cx, |s, cx| {
        s.docker.virtual_disks.clear();
        cx.notify();
    });
    cx.run_until_parked();
    assert!(env
        .state
        .read_with(cx, |s, _| s.docker.virtual_disks.is_empty()));
}

fn subtitle(env: &super::super::tests::Env, cx: &mut VisualTestContext) -> String {
    cx.update(|_, cx| set_language(Language::English, cx));
    env.view
        .read_with(cx, |v, cx| v.subtitle(cx))
        .unwrap()
        .to_string()
}

#[gpui_kit::test]
fn the_subtitle_names_podman_when_the_socket_is_podmans(cx: &mut TestAppContext) {
    let mut snapshot = fake_snapshot();
    snapshot.daemon = Daemon::new(
        Some("5.2.0".into()),
        "unix:///run/user/1000/podman/podman.sock",
    );
    let (env, cx) = open_with(cx, Ok(snapshot));
    load(&env, cx);
    let text = subtitle(&env, cx);
    assert!(
        text.starts_with("Podman 5.2.0 · /run/user/1000/podman/podman.sock · "),
        "{text}"
    );
    assert!(!text.contains("Docker"));
}

#[gpui_kit::test]
fn the_subtitle_names_podman_without_a_version(cx: &mut TestAppContext) {
    let mut snapshot = fake_snapshot();
    snapshot.daemon = Daemon::new(None, "/run/podman/podman.sock");
    let (env, cx) = open_with(cx, Ok(snapshot));
    load(&env, cx);
    let text = subtitle(&env, cx);
    assert!(
        text.starts_with("Podman · /run/podman/podman.sock · "),
        "{text}"
    );
}

#[gpui_kit::test]
fn the_subtitle_keeps_saying_docker_for_a_docker_socket(cx: &mut TestAppContext) {
    let (env, cx) = open_loaded(cx);
    let text = subtitle(&env, cx);
    assert!(text.starts_with("Docker 27.4.1 · "), "{text}");
    assert!(!text.contains("Podman"));
}
