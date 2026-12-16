//! Tareas de mantenimiento sugeridas (E4). Solo funciones puras sobre `App` fabricadas.

use midiskscope_apps::{maintenance, App, Maintenance, MaintenanceKind, Source, Uninstall};

fn app(name: &str, version: &str, source: Source, size: Option<u64>) -> App {
    App {
        name: name.into(),
        version: version.into(),
        publisher: None,
        size,
        source,
        installed: None,
        package: name.into(),
        uninstall: Uninstall::Unknown,
    }
}

fn apt(name: &str, size: Option<u64>) -> App {
    app(name, "1", Source::Apt, size)
}

fn kinds(apps: &[App]) -> Vec<MaintenanceKind> {
    maintenance(apps).iter().map(|m| m.kind).collect()
}

#[test]
fn no_apps_means_no_tasks() {
    assert!(maintenance(&[]).is_empty());
    assert!(maintenance(&[app("x", "1", Source::AppImage, None)]).is_empty());
    assert!(maintenance(&[app("x", "1", Source::Windows, None)]).is_empty());
}

#[test]
fn flatpak_and_snap_tasks_appear_only_with_apps_of_that_origin() {
    let flatpak = [app("org.a.B", "1", Source::Flatpak, None)];
    assert_eq!(kinds(&flatpak), [MaintenanceKind::FlatpakUnused]);
    let snap = [app("core22", "1", Source::Snap, Some(5))];
    assert_eq!(kinds(&snap), [MaintenanceKind::SnapRevisions]);
    let both = [snap[0].clone(), flatpak[0].clone()];
    // Orden fijo: Flatpak y luego Snap, sea cual sea el de las aplicaciones.
    assert_eq!(
        kinds(&both),
        [
            MaintenanceKind::FlatpakUnused,
            MaintenanceKind::SnapRevisions
        ]
    );
    let task = &maintenance(&flatpak)[0];
    assert_eq!((task.count, task.size), (None, None));
}

#[test]
fn apt_kernels_count_all_but_the_newest_and_sum_their_size() {
    let apps = [
        apt("linux-image-6.8.0-40-generic", Some(100)),
        apt("linux-image-6.8.0-45-generic", Some(200)),
        apt("linux-image-6.5.0-10-generic", Some(50)),
    ];
    assert_eq!(
        maintenance(&apps),
        [Maintenance {
            kind: MaintenanceKind::AptKernels,
            count: Some(2),
            size: Some(150),
        }]
    );
}

#[test]
fn the_apt_metapackage_does_not_count_as_a_kernel() {
    let apps = [
        apt("linux-image-generic", Some(1)),
        apt("linux-image-6.8.0-45-generic", Some(200)),
        apt("linux-image-virtual", Some(1)),
        apt("linux-headers-6.8.0-45-generic", Some(1)),
    ];
    assert!(maintenance(&apps).is_empty());
}

#[test]
fn a_single_kernel_gives_no_task() {
    assert!(maintenance(&[apt("linux-image-6.8.0-45-generic", Some(1))]).is_empty());
    let dnf = [app("kernel-core", "6.9.0", Source::Dnf, Some(1))];
    assert!(maintenance(&dnf).is_empty());
}

#[test]
fn the_newest_kernel_uses_natural_version_order() {
    // Como texto «6.10» < «6.9»; por versión, 6.10 es el más nuevo y se conserva.
    let apps = [
        apt("linux-image-6.9.0-1-generic", Some(100)),
        apt("linux-image-6.10.0-1-generic", Some(1000)),
    ];
    let task = &maintenance(&apps)[0];
    assert_eq!(task.count, Some(1));
    assert_eq!(task.size, Some(100));
}

#[test]
fn old_kernels_size_is_unknown_if_any_of_them_has_none() {
    let apps = [
        apt("linux-image-6.5.0-1-generic", Some(10)),
        apt("linux-image-6.6.0-1-generic", None),
        apt("linux-image-6.8.0-1-generic", Some(30)),
    ];
    let task = &maintenance(&apps)[0];
    assert_eq!(task.count, Some(2));
    assert_eq!(task.size, None);
}

#[test]
fn the_newest_kernel_size_does_not_matter_when_unknown() {
    let apps = [
        apt("linux-image-6.5.0-1-generic", Some(10)),
        apt("linux-image-6.8.0-1-generic", None),
    ];
    assert_eq!(maintenance(&apps)[0].size, Some(10));
}

#[test]
fn dnf_kernels_use_kernel_core_and_its_version() {
    let apps = [
        app("kernel-core", "6.9.5-200", Source::Dnf, Some(40)),
        app("kernel-core", "6.10.2-100", Source::Dnf, Some(45)),
        app("kernel-core", "6.8.1-300", Source::Dnf, Some(30)),
        // Otros paquetes y el metapaquete no cuentan.
        app("kernel-modules", "6.8.1-300", Source::Dnf, Some(500)),
        app("kernel", "6.1", Source::Dnf, Some(900)),
    ];
    assert_eq!(
        maintenance(&apps),
        [Maintenance {
            kind: MaintenanceKind::DnfKernels,
            count: Some(2),
            size: Some(70),
        }]
    );
}

#[test]
fn dnf_falls_back_to_the_kernel_package_without_kernel_core() {
    let apps = [
        app("kernel", "5.14.0-1", Source::Dnf, Some(10)),
        app("kernel", "5.14.0-2", Source::Dnf, Some(20)),
    ];
    let task = &maintenance(&apps)[0];
    assert_eq!(task.kind, MaintenanceKind::DnfKernels);
    assert_eq!((task.count, task.size), (Some(1), Some(10)));
}

#[test]
fn kernels_of_other_origins_are_ignored() {
    let apps = [
        app("linux-image-6.5.0-1-generic", "1", Source::Snap, Some(1)),
        app("linux-image-6.8.0-1-generic", "1", Source::Pacman, Some(1)),
        app("kernel-core", "1", Source::Apt, Some(1)),
        app("kernel-core", "2", Source::Apt, Some(1)),
    ];
    let found = kinds(&apps);
    assert_eq!(found, [MaintenanceKind::SnapRevisions]);
}

#[test]
fn every_kind_has_a_distinct_id_and_a_non_empty_command() {
    let all = [
        MaintenanceKind::FlatpakUnused,
        MaintenanceKind::SnapRevisions,
        MaintenanceKind::AptKernels,
        MaintenanceKind::DnfKernels,
    ];
    let mut ids: Vec<_> = all.iter().map(|k| k.id()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), all.len());
    assert!(all.iter().all(|k| !k.command().is_empty()));
    assert_eq!(
        MaintenanceKind::FlatpakUnused.command(),
        "flatpak uninstall --unused"
    );
    assert_eq!(
        MaintenanceKind::AptKernels.command(),
        "sudo apt autoremove --purge"
    );
    assert_eq!(
        MaintenanceKind::DnfKernels.command(),
        "sudo dnf remove --oldinstallonly"
    );
    assert!(MaintenanceKind::SnapRevisions
        .command()
        .contains("--revision"));
    assert_eq!(MaintenanceKind::AptKernels.id(), "apt-kernels");
}
