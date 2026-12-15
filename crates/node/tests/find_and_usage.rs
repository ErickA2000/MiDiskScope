use std::fs;
use std::path::Path;

use midiskscope_core::CancelToken;
use midiskscope_node::{find_projects, measure, Manager, Project, SearchEvent};

fn write(path: &Path, bytes: usize) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![7u8; bytes]).unwrap();
}

fn found(root: &Path) -> Vec<Project> {
    let mut projects = Vec::new();
    let done = find_projects(root, &[], &CancelToken::new(), &mut |event| {
        if let SearchEvent::Found(project) = event {
            projects.push(project);
        }
    });
    assert!(done);
    projects
}

#[test]
fn finds_projects_but_not_nested_or_hidden_node_modules() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(&root.join("api/package.json"), 0);
    fs::write(root.join("api/package.json"), r#"{"name": "mi-api"}"#).unwrap();
    write(&root.join("api/package-lock.json"), 10);
    write(&root.join("api/node_modules/a/index.js"), 5000);
    // Anidado: forma parte del de arriba.
    write(
        &root.join("api/node_modules/a/node_modules/b/index.js"),
        5000,
    );
    write(&root.join("web/pnpm-lock.yaml"), 10);
    write(&root.join("web/node_modules/x.js"), 100);
    write(&root.join("mono/packages/ui/yarn.lock"), 10);
    write(&root.join("mono/packages/ui/node_modules/y.js"), 100);
    write(&root.join(".cache/tool/node_modules/z.js"), 100);

    let mut projects = found(root);
    projects.sort_by(|a, b| a.path.cmp(&b.path));
    let summary: Vec<_> = projects
        .iter()
        .map(|p| (p.name.as_str(), p.manager))
        .collect();
    assert_eq!(
        summary,
        [
            ("mi-api", Manager::Npm),
            ("ui", Manager::Yarn),
            ("web", Manager::Pnpm),
        ]
    );
    let api = &projects[0];
    assert!(api.size >= 10_000, "{}", api.size);
    assert_eq!(api.size, api.freeable);
    assert!(api.last_activity > 0);
    assert_eq!(api.node_modules(), root.join("api/node_modules"));
}

#[test]
fn global_package_folders_are_not_projects() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        &root.join("global/lib/node_modules/typescript/index.js"),
        100,
    );
    write(&root.join("app/node_modules/x.js"), 100);
    let mut projects = Vec::new();
    let excluded = [root.join("global/lib/node_modules")];
    find_projects(root, &excluded, &CancelToken::new(), &mut |event| {
        if let SearchEvent::Found(project) = event {
            projects.push(project.path);
        }
    });
    assert_eq!(projects, [root.join("app")]);
}

#[cfg(unix)]
#[test]
fn symlinks_are_not_followed() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(&root.join("real/node_modules/a.js"), 100);
    std::os::unix::fs::symlink(root.join("real"), root.join("link")).unwrap();
    let projects = found(root);
    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0].path, root.join("real"));
}

#[test]
fn a_cancelled_search_stops() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir.path().join("a/node_modules/x.js"), 10);
    let cancel = CancelToken::new();
    cancel.cancel();
    let mut events = 0;
    assert!(!find_projects(dir.path(), &[], &cancel, &mut |_| events += 1));
    assert_eq!(events, 0);
}

/// Criterio de aceptación de la Fase 4: lo enlazado al store de pnpm no cuenta como liberable.
#[test]
fn hard_links_to_a_store_are_not_freeable() {
    let dir = tempfile::tempdir().unwrap();
    let store = dir.path().join("store");
    let modules = dir.path().join("web/node_modules");
    write(&store.join("big.js"), 64 * 1024);
    write(&modules.join("own.js"), 16 * 1024);
    fs::create_dir_all(modules.join(".pnpm")).unwrap();
    fs::hard_link(store.join("big.js"), modules.join(".pnpm/big.js")).unwrap();
    // Dos nombres dentro de la misma carpeta: se cuenta una vez y sí se libera.
    write(&modules.join("twice.js"), 8 * 1024);
    fs::hard_link(modules.join("twice.js"), modules.join("twice-again.js")).unwrap();

    let usage = measure(&modules, &CancelToken::new());
    let missing = measure(&dir.path().join("missing"), &CancelToken::new());
    assert_eq!(missing, Default::default());
    // El tamaño incluye el archivo enlazado una sola vez.
    assert!(usage.size >= (64 + 16 + 8) * 1024, "{usage:?}");
    assert!(usage.size < (64 + 16 + 8 + 8 + 64) * 1024, "{usage:?}");
    // Lo liberable no incluye lo que sigue en el store.
    assert!(usage.freeable >= (16 + 8) * 1024, "{usage:?}");
    assert!(usage.freeable < usage.size - 60 * 1024, "{usage:?}");

    // El store mide lo mismo, aunque esté enlazado desde el proyecto.
    let store_usage = measure(&store, &CancelToken::new());
    assert!(store_usage.size >= 64 * 1024);
}
