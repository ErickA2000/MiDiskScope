//! Casos límite de `find_projects` y `measure` sobre directorios temporales.

use std::fs;
use std::path::{Path, PathBuf};

use midiskscope_core::CancelToken;
use midiskscope_node::{find_projects, measure, Manager, Project, SearchEvent};

fn write(path: &Path, bytes: usize) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![7u8; bytes]).unwrap();
}

fn events(root: &Path, excluded: &[PathBuf]) -> Vec<SearchEvent> {
    let mut events = Vec::new();
    find_projects(root, excluded, &CancelToken::new(), &mut |e| events.push(e));
    events
}

fn projects(root: &Path) -> Vec<Project> {
    let mut found: Vec<_> = events(root, &[])
        .into_iter()
        .filter_map(|e| match e {
            SearchEvent::Found(project) => Some(project),
            SearchEvent::Visiting(_) => None,
        })
        .collect();
    found.sort_by(|a, b| a.path.cmp(&b.path));
    found
}

fn single(root: &Path) -> Project {
    let mut found = projects(root);
    assert_eq!(found.len(), 1);
    found.remove(0)
}

#[test]
fn a_missing_root_finishes_without_results() {
    let dir = tempfile::tempdir().unwrap();
    let mut found = Vec::new();
    let done = find_projects(
        &dir.path().join("missing"),
        &[],
        &CancelToken::new(),
        &mut |e| found.push(e),
    );
    assert!(done);
    assert!(found.iter().all(|e| matches!(e, SearchEvent::Visiting(_))));
}

#[test]
fn the_first_event_is_the_root_being_visited() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir.path().join("a/node_modules/x.js"), 1);
    let first = events(dir.path(), &[]).remove(0);
    assert_eq!(first, SearchEvent::Visiting(dir.path().to_path_buf()));
}

#[test]
fn a_root_with_no_node_modules_finds_nothing() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir.path().join("src/main.js"), 10);
    assert!(projects(dir.path()).is_empty());
}

#[test]
fn an_empty_node_modules_is_a_project_that_frees_nothing() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("app/node_modules")).unwrap();
    let project = single(dir.path());
    assert_eq!((project.size, project.freeable), (0, 0));
    assert_eq!(project.name, "app");
}

#[test]
fn the_name_falls_back_to_the_folder_when_package_json_is_unusable() {
    let broken = [
        ("broken", "{ not json"),
        ("noname", r#"{"version": "1"}"#),
        ("empty", r#"{"name": ""}"#),
        ("blank", r#"{"name": "   "}"#),
        ("number", r#"{"name": 5}"#),
    ];
    for (folder, json) in broken {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join(folder).join("node_modules/x.js"), 1);
        fs::write(dir.path().join(folder).join("package.json"), json).unwrap();
        assert_eq!(single(dir.path()).name, folder, "{json}");
    }
}

#[test]
fn the_name_of_package_json_is_trimmed() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir.path().join("app/node_modules/x.js"), 1);
    fs::write(
        dir.path().join("app/package.json"),
        r#"{"name": "  api  "}"#,
    )
    .unwrap();
    assert_eq!(single(dir.path()).name, "api");
}

#[test]
fn the_manager_comes_from_the_lock_file_or_from_node_modules() {
    // Cada caso: archivos del proyecto y gestor esperado.
    let cases: [(&[&str], Manager); 7] = [
        (&["pnpm-lock.yaml"], Manager::Pnpm),
        (&["node_modules/.pnpm/x"], Manager::Pnpm),
        (&["yarn.lock"], Manager::Yarn),
        (&["node_modules/.yarn-integrity"], Manager::Yarn),
        (&["package-lock.json"], Manager::Npm),
        (&["node_modules/.package-lock.json"], Manager::Npm),
        (&[], Manager::Unknown),
    ];
    for (files, expected) in cases {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("app/node_modules")).unwrap();
        for file in files {
            write(&dir.path().join("app").join(file), 1);
        }
        assert_eq!(single(dir.path()).manager, expected, "{files:?}");
    }
}

#[test]
fn a_pnpm_lock_wins_over_other_lock_files() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("app/node_modules")).unwrap();
    write(&dir.path().join("app/package-lock.json"), 1);
    write(&dir.path().join("app/yarn.lock"), 1);
    write(&dir.path().join("app/pnpm-lock.yaml"), 1);
    assert_eq!(single(dir.path()).manager, Manager::Pnpm);
}

#[test]
fn folders_next_to_a_node_modules_are_still_searched() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir.path().join("mono/node_modules/x.js"), 1);
    write(&dir.path().join("mono/packages/ui/node_modules/y.js"), 1);
    let found: Vec<_> = projects(dir.path()).into_iter().map(|p| p.path).collect();
    assert_eq!(
        found,
        [dir.path().join("mono"), dir.path().join("mono/packages/ui")]
    );
}

#[test]
fn projects_are_reported_in_alphabetical_order() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["c", "a", "b"] {
        write(&dir.path().join(name).join("node_modules/x.js"), 1);
    }
    let order: Vec<_> = events(dir.path(), &[])
        .into_iter()
        .filter_map(|e| match e {
            SearchEvent::Found(p) => Some(p.name),
            SearchEvent::Visiting(_) => None,
        })
        .collect();
    assert_eq!(order, ["a", "b", "c"]);
}

#[test]
fn an_excluded_folder_is_matched_even_when_written_differently() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(&root.join("global/lib/node_modules/ts/index.js"), 1);
    write(&root.join("app/node_modules/x.js"), 1);
    let excluded = [root.join("global/../global/lib/node_modules")];
    let found: Vec<_> = events(root, &excluded)
        .into_iter()
        .filter_map(|e| match e {
            SearchEvent::Found(p) => Some(p.path),
            SearchEvent::Visiting(_) => None,
        })
        .collect();
    assert_eq!(found, [root.join("app")]);
}

#[test]
fn cancelling_inside_a_callback_stops_before_the_next_project() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["a", "b"] {
        write(&dir.path().join(name).join("node_modules/x.js"), 1);
    }
    let cancel = CancelToken::new();
    let mut found = Vec::new();
    let done = find_projects(dir.path(), &[], &cancel, &mut |event| {
        if let SearchEvent::Found(project) = event {
            found.push(project.name);
            cancel.cancel();
        }
    });
    assert!(!done);
    assert_eq!(found, ["a"]);
}

#[cfg(unix)]
#[test]
fn the_last_activity_ignores_what_changes_inside_node_modules() {
    use std::fs::File;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    let dir = tempfile::tempdir().unwrap();
    let app = dir.path().join("app");
    write(&app.join("package.json"), 1);
    write(&app.join("node_modules/fresh.js"), 1);
    let old = UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    let set = |path: &Path| File::open(path).unwrap().set_modified(old).unwrap();
    set(&app.join("package.json"));
    set(&app);
    assert!(SystemTime::now() > old);

    assert_eq!(single(dir.path()).last_activity, 1_000_000_000);
}

#[test]
fn measuring_a_missing_folder_or_a_file_gives_nothing() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir.path().join("file.js"), 100);
    let cancel = CancelToken::new();
    assert_eq!(
        measure(&dir.path().join("nope"), &cancel),
        Default::default()
    );
    assert_eq!(
        measure(&dir.path().join("file.js"), &cancel),
        Default::default()
    );
}

#[test]
fn measuring_an_empty_folder_gives_zero() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(measure(dir.path(), &CancelToken::new()), Default::default());
}

#[test]
fn a_cancelled_measure_counts_nothing() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir.path().join("a/big.bin"), 64 * 1024);
    let cancel = CancelToken::new();
    cancel.cancel();
    assert_eq!(measure(dir.path(), &cancel), Default::default());
}

#[test]
fn a_plain_folder_frees_everything_it_uses() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir.path().join("a/b/big.bin"), 64 * 1024);
    let usage = measure(dir.path(), &CancelToken::new());
    assert!(usage.size >= 64 * 1024, "{usage:?}");
    assert_eq!(usage.size, usage.freeable);
}

#[cfg(unix)]
#[test]
fn measuring_does_not_follow_symlinks() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir.path().join("outside/big.bin"), 256 * 1024);
    let modules = dir.path().join("modules");
    write(&modules.join("small.js"), 10);
    std::os::unix::fs::symlink(dir.path().join("outside"), modules.join("link")).unwrap();
    let usage = measure(&modules, &CancelToken::new());
    assert!(usage.size < 256 * 1024, "{usage:?}");
}

#[cfg(unix)]
#[test]
fn a_hard_link_whose_other_name_is_outside_is_counted_but_not_freeable() {
    let dir = tempfile::tempdir().unwrap();
    let modules = dir.path().join("modules");
    write(&dir.path().join("store/big.bin"), 128 * 1024);
    fs::create_dir_all(&modules).unwrap();
    fs::hard_link(dir.path().join("store/big.bin"), modules.join("big.bin")).unwrap();
    let usage = measure(&modules, &CancelToken::new());
    assert!(usage.size >= 128 * 1024, "{usage:?}");
    assert_eq!(usage.freeable, 0);
}
