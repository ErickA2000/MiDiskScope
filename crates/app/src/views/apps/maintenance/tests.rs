//! «Mantenimiento»: el botón solo existe si hay tareas, y los textos de cada una están
//! traducidos. El inventario es el falso: nunca se leen los paquetes del equipo.

use gpui_kit::TestAppContext;
use midiskscope_apps::{MaintenanceKind, Source};

use super::*;
use crate::i18n::{set_language, Language};
use crate::state::{fake_app, fake_apps};

const MIB: u64 = 1024 * 1024;

fn has_button(apps: &[InstalledApp], cx: &mut TestAppContext) -> bool {
    cx.update(|cx| maintenance_button(apps, cx).is_some())
}

fn kernel(version: &str, size: Option<u64>) -> InstalledApp {
    fake_app(&format!("linux-image-{version}-generic"), size, Source::Apt)
}

fn english(cx: &mut TestAppContext) {
    cx.update(crate::init);
    cx.update(|cx| set_language(Language::English, cx));
}

#[gpui_kit::test]
fn there_is_no_button_without_apps(cx: &mut TestAppContext) {
    cx.update(crate::init);
    assert!(!has_button(&[], cx));
}

#[gpui_kit::test]
fn there_is_no_button_when_no_task_applies(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let apps = [
        fake_app("Vim", Some(MIB), Source::Apt),
        fake_app("Firefox", Some(MIB), Source::Pacman),
        // Un solo kernel: no hay uno antiguo que quitar.
        kernel("6.8.0-45", Some(MIB)),
    ];
    assert!(!has_button(&apps, cx));
}

#[gpui_kit::test]
fn the_button_appears_with_flatpak_or_snap_apps(cx: &mut TestAppContext) {
    cx.update(crate::init);
    assert!(has_button(&[fake_app("Steam", None, Source::Flatpak)], cx));
    assert!(has_button(&[fake_app("Blender", None, Source::Snap)], cx));
}

#[gpui_kit::test]
fn the_button_appears_with_more_than_one_kernel(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let apps = [kernel("6.8.0-40", None), kernel("6.8.0-45", None)];
    assert!(has_button(&apps, cx));
}

#[gpui_kit::test]
fn the_sample_inventory_offers_maintenance(cx: &mut TestAppContext) {
    cx.update(crate::init);
    assert!(has_button(&fake_apps(), cx));
}

#[gpui_kit::test]
fn the_summary_is_empty_when_the_count_is_unknown(cx: &mut TestAppContext) {
    english(cx);
    let apps = [fake_app("Steam", None, Source::Flatpak)];
    let tasks = midiskscope_apps::maintenance(&apps);
    assert_eq!(tasks.len(), 1);
    assert_eq!(cx.update(|cx| summary(&tasks[0], cx)), None);
}

#[gpui_kit::test]
fn the_summary_counts_old_kernels_and_adds_their_size(cx: &mut TestAppContext) {
    english(cx);
    let apps = [
        kernel("6.8.0-40", Some(100 * MIB)),
        kernel("6.8.0-41", Some(50 * MIB)),
        kernel("6.8.0-45", Some(70 * MIB)),
    ];
    let tasks = midiskscope_apps::maintenance(&apps);
    assert_eq!(tasks.len(), 1);
    let text = cx.update(|cx| summary(&tasks[0], cx)).unwrap();
    let size = cx.update(|cx| format::size(150 * MIB, cx));
    assert_eq!(text.as_ref(), format!("2 old kernels · {size}"));
}

#[gpui_kit::test]
fn the_summary_omits_the_size_when_a_kernel_has_none(cx: &mut TestAppContext) {
    english(cx);
    let apps = [
        kernel("6.8.0-40", None),
        kernel("6.8.0-41", Some(MIB)),
        kernel("6.8.0-45", Some(MIB)),
    ];
    let tasks = midiskscope_apps::maintenance(&apps);
    let text = cx.update(|cx| summary(&tasks[0], cx)).unwrap();
    assert_eq!(text.as_ref(), "2 old kernels");
}

#[gpui_kit::test]
fn every_task_has_a_translated_title_and_description(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let kinds = [
        MaintenanceKind::FlatpakUnused,
        MaintenanceKind::SnapRevisions,
        MaintenanceKind::AptKernels,
        MaintenanceKind::DnfKernels,
    ];
    for kind in kinds {
        for key in [
            format!("maintenance-{}", kind.id()),
            format!("maintenance-{}-desc", kind.id()),
        ] {
            let text = cx.update(|cx| t(&key, cx));
            assert_ne!(text.as_ref(), key, "falta la clave {key}");
        }
        assert!(!kind.command().is_empty());
    }
}

#[gpui_kit::test]
fn the_summary_uses_the_singular_for_one_old_kernel(cx: &mut TestAppContext) {
    english(cx);
    let apps = [kernel("6.8.0-40", Some(MIB)), kernel("6.8.0-45", Some(MIB))];
    let tasks = midiskscope_apps::maintenance(&apps);
    let text = cx.update(|cx| summary(&tasks[0], cx)).unwrap();
    assert!(text.starts_with("1 old kernel ·"), "{text}");
}
