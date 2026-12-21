//! La API pública del crate, tal como la usa la aplicación. Nunca se leen los paquetes del
//! equipo ni se ejecuta ningún gestor: solo las funciones puras y un inventario falso.

use std::path::Path;
use std::sync::Mutex;

use midiskscope_apps::{
    parse_dpkg, parse_flatpak, parse_pacman_desc, parse_rpm, parse_snap, App, Inventory, Source,
    Uninstall, DPKG_FORMAT, FLATPAK_COLUMNS, RPM_FORMAT,
};
use midiskscope_core::CancelToken;

fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    std::fs::read_to_string(path).unwrap()
}

fn all_fixture_apps() -> Vec<App> {
    let mut apps = parse_dpkg(&fixture("dpkg-query.txt"));
    apps.extend(parse_rpm(&fixture("rpm-qa.txt")));
    apps.extend(parse_pacman_desc(&fixture("pacman-desc.txt")));
    apps.extend(parse_flatpak(&fixture("flatpak-list.txt")));
    apps.extend(
        parse_snap(&fixture("snap-list.txt"))
            .into_iter()
            .map(|(a, _)| a),
    );
    apps
}

#[test]
fn every_linux_fixture_suggests_a_command_and_never_runs_anything() {
    let apps = all_fixture_apps();
    assert!(!apps.is_empty());
    for app in &apps {
        assert!(
            matches!(app.uninstall, Uninstall::Command(_)),
            "{}: {:?}",
            app.name,
            app.uninstall
        );
        assert!(!app.name.is_empty());
        assert!(!app.package.is_empty());
    }
}

#[test]
fn each_fixture_reports_its_own_source() {
    let source_of = |apps: Vec<App>| -> Vec<Source> { apps.iter().map(|a| a.source).collect() };
    assert!(source_of(parse_dpkg(&fixture("dpkg-query.txt")))
        .iter()
        .all(|s| *s == Source::Apt));
    assert!(source_of(parse_rpm(&fixture("rpm-qa.txt")))
        .iter()
        .all(|s| *s == Source::Dnf));
    assert!(source_of(parse_flatpak(&fixture("flatpak-list.txt")))
        .iter()
        .all(|s| *s == Source::Flatpak));
    let snaps: Vec<_> = parse_snap(&fixture("snap-list.txt"));
    assert!(snaps.iter().all(|(a, _)| a.source == Source::Snap));
}

#[test]
fn query_formats_have_as_many_columns_as_the_parsers_expect() {
    assert_eq!(DPKG_FORMAT.trim_end_matches('\n').split('\t').count(), 6);
    assert_eq!(RPM_FORMAT.trim_end_matches('\n').split('\t').count(), 5);
    assert_eq!(FLATPAK_COLUMNS.split(',').count(), 5);
}

#[test]
fn a_line_built_from_the_dpkg_format_is_parsed() {
    // Lo que escribiría dpkg-query para una línea cualquiera del formato.
    let line = DPKG_FORMAT
        .replace("${Package}", "demo")
        .replace("${Version}", "1.2")
        .replace("${Installed-Size}", "2048")
        .replace("${Maintainer}", "Ana <ana@example.org>")
        .replace("${db:Status-Abbrev}", "ii ")
        .replace("${binary:Package}", "demo:amd64");
    let apps = parse_dpkg(&line);
    assert_eq!(apps.len(), 1);
    assert_eq!(apps[0].size, Some(2048 * 1024));
    assert_eq!(apps[0].package, "demo:amd64");
}

/// Inventario falso: lo que haga el mundo exterior no importa.
struct Fixed {
    apps: Vec<App>,
    opened: Mutex<Vec<String>>,
}

impl Inventory for Fixed {
    fn load(&self, cancel: &CancelToken) -> Vec<App> {
        if cancel.is_cancelled() {
            Vec::new()
        } else {
            self.apps.clone()
        }
    }

    fn open_uninstaller(&self, app: &App) -> Result<(), String> {
        self.opened.lock().unwrap().push(app.name.clone());
        Ok(())
    }
}

#[test]
fn an_inventory_is_usable_as_a_trait_object_and_honours_cancellation() {
    let fixed = Fixed {
        apps: all_fixture_apps(),
        opened: Mutex::new(Vec::new()),
    };
    let inventory: &dyn Inventory = &fixed;
    let cancel = CancelToken::new();
    assert_eq!(inventory.load(&cancel).len(), fixed.apps.len());
    cancel.cancel();
    assert!(inventory.load(&cancel).is_empty());
    inventory.open_uninstaller(&fixed.apps[0]).unwrap();
    assert_eq!(fixed.opened.lock().unwrap().len(), 1);
}

#[cfg(not(windows))]
#[test]
fn the_system_inventory_has_no_uninstaller_to_open_outside_windows() {
    let app = all_fixture_apps().remove(0);
    let error = midiskscope_apps::SystemInventory
        .open_uninstaller(&app)
        .unwrap_err();
    assert!(error.contains(&app.name), "{error}");
}
