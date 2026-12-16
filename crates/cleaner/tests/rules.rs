//! Reglas incluidas y análisis (`analyze`). Solo se lee el disco de un `TempDir`.

mod common;

use std::fs;
use std::time::{Duration, SystemTime};

use midiskscope_cleaner::{
    analyze, linux_rules, preview_rules, windows_rules, AdminTask, DeleteMode, Places, Risk, Rule,
};
use midiskscope_core::{CancelToken, ProtectedPaths};

use common::*;

fn bundled() -> Vec<(&'static str, Vec<Rule>)> {
    vec![("linux", linux_rules()), ("windows", windows_rules())]
}

#[test]
fn bundled_rule_files_parse_and_have_unique_ids() {
    for (name, rules) in bundled() {
        assert!(!rules.is_empty(), "{name} no tiene reglas");
        let mut ids: Vec<_> = rules.iter().map(|r| r.id.clone()).collect();
        ids.sort();
        let total = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), total, "ids repetidos en {name}");
        assert!(ids.iter().all(|id| !id.is_empty()), "{name}");
    }
}

#[test]
fn no_high_risk_rule_is_selected_by_default() {
    for (name, rules) in bundled() {
        for rule in rules.iter().filter(|r| r.risk == Risk::High) {
            assert!(!rule.selected, "{name}/{} es de riesgo alto", rule.id);
        }
    }
}

#[test]
fn bundled_admin_rules_are_permanent_only() {
    for (name, rules) in bundled() {
        for rule in rules.iter().filter(|r| r.admin.is_some()) {
            assert!(rule.is_permanent_only(), "{name}/{}", rule.id);
        }
    }
    let trash = linux_rules().into_iter().find(|r| r.id == "trash").unwrap();
    assert!(
        trash.is_permanent_only(),
        "la papelera no pasa por la papelera"
    );
}

#[test]
fn plain_rules_can_go_through_the_trash() {
    let rule = rules(APP_RULE).remove(0);
    assert!(!rule.is_permanent_only());
}

#[test]
fn linux_rules_only_use_linux_helper_tasks_and_windows_ones_only_windows() {
    let windows = [
        AdminTask::WindowsTemp,
        AdminTask::WindowsUpdate,
        AdminTask::WindowsDumps,
    ];
    for rule in linux_rules().iter().filter_map(|r| r.admin) {
        assert!(!windows.contains(&rule), "{rule:?} en linux.toml");
    }
    for rule in windows_rules().iter().filter_map(|r| r.admin) {
        assert!(windows.contains(&rule), "{rule:?} en windows.toml");
    }
}

#[test]
fn bundled_targets_use_known_places() {
    let known = [
        "home",
        "cache",
        "config",
        "data",
        "app_data",
        "local_app_data",
        "temp",
        "windows",
    ];
    for (name, source) in [
        ("linux", include_str!("../rules/linux.toml")),
        ("windows", include_str!("../rules/windows.toml")),
    ] {
        for line in source
            .lines()
            .filter(|l| l.trim_start().starts_with("path"))
        {
            let path = line.split('"').nth(1).unwrap();
            if let Some(rest) = path.strip_prefix('{') {
                let place = rest.split('}').next().unwrap();
                assert!(known.contains(&place), "{name}: {path}");
            }
        }
    }
}

#[test]
fn bundled_process_names_are_lowercase() {
    // La comparación con los procesos en marcha se hace en minúsculas.
    for source in [
        include_str!("../rules/linux.toml"),
        include_str!("../rules/windows.toml"),
    ] {
        for line in source.lines().filter(|l| l.contains("processes = [")) {
            let list = line.split("processes = [").nth(1).unwrap();
            assert_eq!(list, list.to_lowercase(), "{line}");
        }
    }
}

#[test]
fn unknown_fields_are_rejected_everywhere() {
    let rule = |extra: &str| format!("[[rule]]\nid = \"a\"\nrisk = \"low\"\n{extra}\n");
    let target = "[[rule.target]]\npath = \"{home}\"\n";
    assert!(Rule::parse(&rule(target)).is_ok());
    for bad in [
        rule("colour = 1"),
        rule(&format!("{target}depth = 2")),
        rule("app = { name = \"X\", processes = [], extra = 1 }"),
        format!("version = 1\n{}", rule("")),
    ] {
        assert!(Rule::parse(&bad).is_err(), "{bad}");
    }
}

#[test]
fn invalid_rules_are_errors() {
    for bad in [
        "[[rule]]\nid = \"a\"\n",                                    // sin riesgo
        "[[rule]]\nid = \"a\"\nrisk = \"extreme\"\n",                // riesgo desconocido
        "[[rule]]\nid = \"a\"\nrisk = \"low\"\nkind = \"disk\"\n",   // tipo desconocido
        "[[rule]]\nid = \"a\"\nrisk = \"low\"\nadmin = \"rm-rf\"\n", // tarea desconocida
        "[[rule]]\nrisk = \"low\"\n",                                // sin id
        "esto no es toml",
        "",
    ] {
        assert!(Rule::parse(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn entries_select_each_direct_child_whole() {
    let home = home();
    let app = cache(&home);
    write(app.join("a.txt"), 5);
    write(app.join("dir/b"), 3);
    write(app.join("dir/deep/c"), 4);
    let found = analyze_now(APP_RULE, &home);
    assert_eq!(found.len(), 1);
    let analysis = &found[0];
    assert_eq!(unit_paths(analysis), [app.join("a.txt"), app.join("dir")]);
    assert_eq!((analysis.size(), analysis.files()), (12, 3));
    assert_eq!(analysis.groups.len(), 1);
    assert_eq!(analysis.groups[0].path, app);
    assert!(analysis.is_selectable() && !analysis.is_unknown);
}

#[test]
fn analysis_does_not_touch_the_disk() {
    let home = home();
    write(cache(&home).join("dir/a"), 5);
    analyze_now(APP_RULE, &home);
    assert!(cache(&home).join("dir/a").exists());
}

#[test]
fn select_files_picks_every_file_at_any_depth() {
    let home = home();
    let app = cache(&home);
    write(app.join("a"), 1);
    write(app.join("d/b"), 2);
    write(app.join("d/e/c"), 4);
    let source = with_target("select = \"files\"");
    let found = analyze_now(&source, &home);
    assert_eq!(
        unit_paths(&found[0]),
        [app.join("a"), app.join("d/b"), app.join("d/e/c")]
    );
    assert_eq!(found[0].size(), 7);
}

#[test]
fn exclude_skips_children_by_exact_name() {
    let home = home();
    let app = cache(&home);
    write(app.join("keep/x"), 1);
    write(app.join("keep2"), 1);
    write(app.join("drop"), 1);
    let source = with_target("exclude = [\"keep\"]");
    let found = analyze_now(&source, &home);
    assert_eq!(unit_paths(&found[0]), [app.join("drop"), app.join("keep2")]);
}

#[test]
fn extensions_match_any_dotted_part_but_not_substrings() {
    let home = home();
    let app = cache(&home);
    for name in [
        "a.log",
        "a.log.1",
        "logic.txt",
        "log",
        "b.logx",
        "sub/c.log.gz",
    ] {
        write(app.join(name), 1);
    }
    let source = with_target("select = \"files\"\nextensions = [\"log\"]");
    let found = analyze_now(&source, &home);
    assert_eq!(
        unit_paths(&found[0]),
        [
            app.join("a.log"),
            app.join("a.log.1"),
            app.join("sub/c.log.gz")
        ]
    );
}

#[test]
fn star_matches_any_folder_and_ignores_files() {
    let home = home();
    let cache_dir = home.path().join(".cache");
    write(cache_dir.join("one/Cache/a"), 1);
    write(cache_dir.join("two/Cache/b"), 2);
    write(cache_dir.join("three/other/c"), 4);
    write(cache_dir.join("file"), 8);
    let source = APP_RULE.replace("{cache}/app", "{cache}/*/Cache");
    let found = analyze_now(&source, &home);
    let paths: Vec<_> = found[0].groups.iter().map(|g| g.path.clone()).collect();
    assert_eq!(
        paths,
        [cache_dir.join("one/Cache"), cache_dir.join("two/Cache")]
    );
    assert_eq!(found[0].size(), 3);
}

#[test]
fn unknown_variable_or_missing_folder_gives_no_analysis() {
    let home = home();
    write(cache(&home).join("a"), 1);
    let unknown = APP_RULE.replace("{cache}", "{nope}");
    assert!(analyze_now(&unknown, &home).is_empty());
    let missing = APP_RULE.replace("app\"", "missing\"");
    assert!(analyze_now(&missing, &home).is_empty());
}

#[test]
fn an_empty_folder_is_listed_but_not_selectable() {
    let home = home();
    fs::create_dir_all(cache(&home)).unwrap();
    let found = analyze_now(APP_RULE, &home);
    assert_eq!(found.len(), 1);
    assert!(found[0].units.is_empty() && !found[0].is_selectable());
}

#[test]
fn without_places_nothing_resolves() {
    let home = home();
    write(cache(&home).join("a"), 1);
    // Sin `{cache}` definido (Places vacío) no hay nada que resolver.
    let found = analyze(
        &rules(APP_RULE),
        &Places::default(),
        SystemTime::now(),
        &CancelToken::new(),
    );
    assert!(found.is_empty());
}

#[cfg(unix)]
#[test]
fn a_target_that_is_a_symlink_is_ignored() {
    let home = home();
    let real = home.path().join("real");
    write(real.join("a"), 1);
    std::os::unix::fs::symlink(&real, cache(&home)).unwrap();
    assert!(analyze_now(APP_RULE, &home).is_empty());
    assert!(real.join("a").exists());
}

#[cfg(unix)]
#[test]
fn star_does_not_pass_through_symlinked_folders() {
    let home = home();
    let cache_dir = home.path().join(".cache");
    let outside = home.path().join("outside");
    write(outside.join("Cache/a"), 1);
    std::os::unix::fs::symlink(&outside, cache_dir.join("link")).unwrap();
    let source = APP_RULE.replace("{cache}/app", "{cache}/*/Cache");
    assert!(analyze_now(&source, &home).is_empty());
}

#[cfg(unix)]
#[test]
fn a_symlink_child_is_one_entry_and_is_not_followed() {
    let home = home();
    let outside = home.path().join("outside");
    write(outside.join("big"), 1000);
    fs::create_dir_all(cache(&home)).unwrap();
    std::os::unix::fs::symlink(&outside, cache(&home).join("link")).unwrap();
    let found = analyze_now(APP_RULE, &home);
    assert_eq!(unit_paths(&found[0]), [cache(&home).join("link")]);
    assert!(
        found[0].size() < 1000,
        "no se suma lo que hay tras el enlace"
    );
}

#[cfg(unix)]
#[test]
fn an_entry_containing_a_socket_is_ignored() {
    use std::os::unix::net::UnixListener;
    let home = home();
    let app = cache(&home);
    write(app.join("fine"), 1);
    write(app.join("busy/data"), 1);
    let _socket = UnixListener::bind(app.join("busy/s")).unwrap();
    let found = analyze_now(APP_RULE, &home);
    assert_eq!(unit_paths(&found[0]), [app.join("fine")]);
}

#[cfg(unix)]
#[test]
fn an_unreadable_target_folder_is_unknown_and_still_selectable() {
    if is_root() {
        return; // root lee cualquier carpeta
    }
    let home = home();
    let app = cache(&home);
    write(app.join("a"), 1);
    set_mode(&app, 0o000);
    let found = analyze_now(APP_RULE, &home);
    set_mode(&app, 0o755);
    assert_eq!(found.len(), 1);
    assert!(found[0].is_unknown && found[0].units.is_empty());
    assert_eq!(found[0].size(), 0);
    assert!(found[0].is_selectable());
}

#[cfg(unix)]
#[test]
fn an_unreadable_subfolder_does_not_hide_the_rest_when_selecting_files() {
    if is_root() {
        return;
    }
    let home = home();
    let app = cache(&home);
    write(app.join("ok"), 1);
    write(app.join("locked/x"), 1);
    set_mode(&app.join("locked"), 0o000);
    let source = with_target("select = \"files\"");
    let found = analyze_now(&source, &home);
    set_mode(&app.join("locked"), 0o755);
    assert_eq!(unit_paths(&found[0]), [app.join("ok")]);
    assert!(!found[0].is_unknown);
}

#[test]
fn min_age_hides_recent_items_until_enough_time_passes() {
    let home = home();
    write(cache(&home).join("new"), 1);
    let source = with_target("min-age-hours = 24");
    let rules = rules(&source);
    let at = |now: SystemTime| analyze(&rules, &places(&home), now, &CancelToken::new());

    let now = at(SystemTime::now());
    assert!(now[0].units.is_empty(), "recién creado");
    assert!(!now[0].is_selectable());
    let almost = at(SystemTime::now() + Duration::from_secs(23 * 3600));
    assert!(almost[0].units.is_empty());
    let later = at(SystemTime::now() + Duration::from_secs(25 * 3600));
    assert_eq!(later[0].units.len(), 1);
    // Un reloj atrasado cuenta como reciente.
    let past = at(SystemTime::now() - Duration::from_secs(3600));
    assert!(past[0].units.is_empty());
}

#[test]
fn a_cancelled_analysis_finds_no_units() {
    let home = home();
    write(cache(&home).join("a"), 1);
    let cancel = CancelToken::new();
    cancel.cancel();
    let found = analyze(&rules(APP_RULE), &places(&home), SystemTime::now(), &cancel);
    assert!(found.iter().all(|a| a.units.is_empty()));
}

#[cfg(target_os = "linux")]
#[test]
fn a_rule_whose_app_is_running_is_not_selectable() {
    let home = home();
    write(cache(&home).join("a"), 1);
    let name = own_process_name();
    let source = format!("{APP_RULE}\n[rule.app]\nname = \"Tests\"\nprocesses = [\"{name}\"]\n");
    let found = analyze_now(&source, &home);
    assert_eq!(found[0].open_app.as_deref(), Some("Tests"));
    assert_eq!(found[0].units.len(), 1);
    assert!(!found[0].is_selectable());

    let other = source.replace(&name, "midiskscope-no-such-process");
    let found = analyze_now(&other, &home);
    assert_eq!(found[0].open_app, None);
    assert!(found[0].is_selectable());
}

#[test]
fn preview_rules_does_not_touch_the_disk_and_adds_up_the_units() {
    let home = home();
    write(cache(&home).join("a"), 5);
    write(cache(&home).join("b/c"), 7);
    let found = analyze_now(APP_RULE, &home);
    let plan = preview_rules(&found, DeleteMode::Permanent, &ProtectedPaths::default());
    assert_eq!(plan.items.len(), 2);
    assert_eq!(plan.total_size(), 12);
    assert!(plan.excluded.is_empty());
    assert!(cache(&home).join("a").exists() && cache(&home).join("b/c").exists());
}

/// En Windows `kind = "trash"` mira la papelera real: estos tests son solo de unix.
#[cfg(unix)]
const MIXED: &str = r#"
[[rule]]
id = "plain"
risk = "low"
[[rule.target]]
path = "{cache}/app"

[[rule]]
id = "trash"
kind = "trash"
risk = "medium"
[[rule.target]]
path = "{data}/Trash/files"

[[rule]]
id = "root-task"
risk = "low"
admin = "apt-cache"
[[rule.target]]
path = "{home}/apt"
"#;

#[cfg(unix)]
fn mixed_home() -> tempfile::TempDir {
    let home = home();
    write(cache(&home).join("a"), 1);
    write(home.path().join(".local/share/Trash/files/t"), 10);
    write(home.path().join("apt/p.deb"), 100);
    home
}

#[cfg(unix)]
#[test]
fn preview_with_trash_mode_omits_trash_and_admin_rules() {
    let home = mixed_home();
    let found = analyze_now(MIXED, &home);
    assert_eq!(found.len(), 3);
    let plan = preview_rules(&found, DeleteMode::ToTrash, &ProtectedPaths::default());
    let paths: Vec<_> = plan.items.iter().map(|i| i.path.clone()).collect();
    assert_eq!(paths, [cache(&home).join("a")]);
}

#[cfg(unix)]
#[test]
fn preview_with_permanent_mode_includes_trash_but_never_admin_units() {
    let home = mixed_home();
    let found = analyze_now(MIXED, &home);
    let plan = preview_rules(&found, DeleteMode::Permanent, &ProtectedPaths::default());
    let mut paths: Vec<_> = plan.items.iter().map(|i| i.path.clone()).collect();
    paths.sort();
    assert_eq!(
        paths,
        [
            cache(&home).join("a"),
            home.path().join(".local/share/Trash/files/t")
        ]
    );
    assert!(!paths.iter().any(|p| p.ends_with("p.deb")));
}
