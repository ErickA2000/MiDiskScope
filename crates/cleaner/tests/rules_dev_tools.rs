//! Reglas de herramientas de desarrollo (Fase 7) sobre un home temporal.

mod common;

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use midiskscope_cleaner::{analyze, linux_rules, windows_rules, Risk, RuleAnalysis};
use midiskscope_core::CancelToken;
use tempfile::TempDir;

use common::*;

fn analyze_linux(home: &TempDir, now: SystemTime) -> Vec<RuleAnalysis> {
    analyze(&linux_rules(), &places(home), now, &CancelToken::new())
}

fn rule<'a>(found: &'a [RuleAnalysis], id: &str) -> Option<&'a RuleAnalysis> {
    found.iter().find(|a| a.rule.id == id)
}

/// Un mes y un día en el futuro: todo lo creado ahora supera cualquier `min-age`.
fn later() -> SystemTime {
    SystemTime::now() + Duration::from_secs(31 * 24 * 3600)
}

#[test]
fn dev_tool_rules_are_not_found_in_an_empty_home() {
    let home = home();
    let found = analyze_linux(&home, later());
    for id in [
        "cargo-cache",
        "pip-cache",
        "uv-cache",
        "yarn-cache",
        "gradle-cache",
        "maven-repo",
        "flatpak-cache",
    ] {
        assert!(rule(&found, id).is_none(), "{id}");
    }
}

#[test]
fn cargo_cache_finds_registry_and_git_checkouts_but_not_bin() {
    let home = home();
    let cargo = home.path().join(".cargo");
    write(
        cargo.join("registry/cache/index.crates.io-1/a-1.0.crate"),
        100,
    );
    write(
        cargo.join("registry/src/index.crates.io-1/a-1.0/lib.rs"),
        50,
    );
    write(cargo.join("git/checkouts/repo-abc/file.rs"), 30);
    write(cargo.join("git/db/repo/objects"), 999);
    write(cargo.join("bin/cargo"), 5000);
    write(cargo.join("registry/index/data"), 777);

    let found = analyze_linux(&home, SystemTime::now());
    let cargo_cache = rule(&found, "cargo-cache").expect("cargo-cache");
    assert_eq!(
        unit_paths(cargo_cache),
        [
            cargo.join("git/checkouts/repo-abc"),
            cargo.join("registry/cache/index.crates.io-1"),
            cargo.join("registry/src/index.crates.io-1"),
        ]
    );
    assert_eq!(cargo_cache.size(), 180);
    assert_eq!(cargo_cache.rule.risk, Risk::Low);
    assert_eq!(cargo_cache.rule.app.as_ref().unwrap().name, "Cargo");
}

#[test]
fn cargo_cache_with_only_bin_finds_nothing() {
    let home = home();
    write(home.path().join(".cargo/bin/cargo"), 5000);
    let found = analyze_linux(&home, SystemTime::now());
    assert!(rule(&found, "cargo-cache").is_none());
}

#[test]
fn pip_uv_and_yarn_find_their_cache_folders() {
    let home = home();
    write(home.path().join(".cache/pip/http/a"), 10);
    write(home.path().join(".cache/uv/wheels/b"), 20);
    write(home.path().join(".cache/yarn/v6/c"), 30);
    write(home.path().join(".yarn/berry/cache/d.zip"), 40);

    let found = analyze_linux(&home, SystemTime::now());
    let sizes = |id: &str| rule(&found, id).map(RuleAnalysis::size);
    assert_eq!(sizes("pip-cache"), Some(10));
    assert_eq!(sizes("uv-cache"), Some(20));
    assert_eq!(sizes("yarn-cache"), Some(70));
    assert_eq!(
        unit_paths(rule(&found, "yarn-cache").unwrap()),
        [
            home.path().join(".cache/yarn/v6"),
            home.path().join(".yarn/berry/cache/d.zip"),
        ]
    );
}

#[test]
fn gradle_and_maven_are_found_with_their_risk() {
    let home = home();
    write(home.path().join(".gradle/caches/modules-2/x.jar"), 15);
    write(home.path().join(".gradle/wrapper/dists/gradle.zip"), 900);
    write(home.path().join(".m2/repository/org/y.jar"), 25);
    write(home.path().join(".m2/settings.xml"), 3);

    let found = analyze_linux(&home, SystemTime::now());
    let gradle = rule(&found, "gradle-cache").unwrap();
    assert_eq!(gradle.size(), 15);
    assert_eq!(gradle.rule.risk, Risk::Medium);
    let maven = rule(&found, "maven-repo").unwrap();
    assert_eq!(maven.size(), 25);
    assert_eq!(maven.rule.risk, Risk::High);
    assert!(
        !maven.rule.selected,
        "una regla de riesgo alto no se marca sola"
    );
}

#[test]
fn flatpak_cache_respects_min_age_of_720_hours() {
    let home = home();
    write(home.path().join(".var/app/org.one.App/cache/tmp/a"), 10);
    // Los datos del usuario de la app no se tocan.
    write(home.path().join(".var/app/org.one.App/data/save"), 99);
    write(home.path().join(".var/app/org.two.App/cache/b"), 20);
    write(home.path().join(".var/app/org.two.App/config/c"), 99);

    let recent = analyze_linux(
        &home,
        SystemTime::now() + Duration::from_secs(29 * 24 * 3600),
    );
    assert!(rule(&recent, "flatpak-cache").is_none_or(|a| a.units.is_empty()));

    let old = analyze_linux(&home, later());
    let flatpak = rule(&old, "flatpak-cache").expect("flatpak-cache");
    assert_eq!(
        unit_paths(flatpak),
        [
            home.path().join(".var/app/org.one.App/cache/tmp"),
            home.path().join(".var/app/org.two.App/cache/b"),
        ]
    );
    assert_eq!(flatpak.size(), 30);
}

#[test]
fn app_cache_skips_pip_uv_and_yarn_and_keeps_the_rest() {
    let home = home();
    for name in ["pip", "uv", "yarn", "other-app"] {
        write(home.path().join(format!(".cache/{name}/f")), 10);
    }
    let found = analyze_linux(&home, later());

    let app_cache = unit_paths(rule(&found, "app-cache").unwrap());
    assert_eq!(app_cache, [home.path().join(".cache/other-app")]);

    // Ninguna ruta aparece en dos reglas: no se cuenta ni se borra dos veces.
    let mut all: Vec<PathBuf> = found.iter().flat_map(unit_paths).collect();
    let total = all.len();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), total, "unidades duplicadas entre reglas");
}

#[test]
fn windows_dev_rules_use_local_app_data_and_have_no_flatpak() {
    let ids: Vec<_> = windows_rules().into_iter().map(|r| r.id).collect();
    for id in [
        "cargo-cache",
        "pip-cache",
        "uv-cache",
        "yarn-cache",
        "gradle-cache",
        "maven-repo",
    ] {
        assert!(ids.iter().any(|i| i == id), "{id}");
    }
    assert!(!ids.iter().any(|i| i == "flatpak-cache"));
    let linux: Vec<_> = linux_rules().into_iter().map(|r| r.id).collect();
    assert!(linux.iter().any(|i| i == "flatpak-cache"));
}

#[test]
fn windows_dev_rules_find_their_folders_in_local_app_data() {
    let home = home();
    write(home.path().join("AppData/Local/pip/Cache/a"), 10);
    write(home.path().join("AppData/Local/uv/cache/b"), 20);
    write(home.path().join("AppData/Local/Yarn/Berry/cache/c"), 30);
    write(home.path().join(".cargo/registry/cache/idx/d.crate"), 40);

    let found = analyze(
        &windows_rules(),
        &places(&home),
        SystemTime::now(),
        &CancelToken::new(),
    );
    let size = |id: &str| rule(&found, id).map(RuleAnalysis::size);
    assert_eq!(size("pip-cache"), Some(10));
    assert_eq!(size("uv-cache"), Some(20));
    assert_eq!(size("yarn-cache"), Some(30));
    assert_eq!(size("cargo-cache"), Some(40));
}

#[test]
fn analyzing_dev_rules_does_not_modify_the_disk() {
    let home = home();
    write(home.path().join(".cargo/registry/cache/idx/d.crate"), 40);
    analyze_linux(&home, later());
    assert!(home
        .path()
        .join(".cargo/registry/cache/idx/d.crate")
        .exists());
    assert_eq!(fs::read_dir(home.path().join(".cargo")).unwrap().count(), 1);
}
