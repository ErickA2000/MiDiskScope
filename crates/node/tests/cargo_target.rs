//! Carpetas `target` de Rust en `find_projects`: solo cuentan las creadas por Cargo.

use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

use midiskscope_core::CancelToken;
use midiskscope_node::{find_projects, Manager, Project, SearchEvent};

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
    projects.sort_by(|a, b| a.path.cmp(&b.path));
    projects
}

/// Un proyecto de Rust con su `target` marcado por Cargo.
fn cargo_project(dir: &Path, manifest: &str) {
    write(&dir.join("Cargo.toml"), 0);
    fs::write(dir.join("Cargo.toml"), manifest).unwrap();
    write(&dir.join("target/CACHEDIR.TAG"), 10);
    write(&dir.join("target/debug/app"), 4000);
}

#[test]
fn a_cargo_target_is_found_with_manager_name_and_size() {
    let dir = tempfile::tempdir().unwrap();
    cargo_project(dir.path(), "[package]\nname = \"mi-crate\"\n");

    let projects = found(dir.path());
    assert_eq!(projects.len(), 1);
    let project = &projects[0];
    assert_eq!(project.manager, Manager::Cargo);
    assert_eq!(project.name, "mi-crate");
    assert_eq!(project.path, dir.path());
    assert_eq!(project.build_dir(), dir.path().join("target"));
    assert!(project.size >= 4010, "{}", project.size);
    assert_eq!(project.size, project.freeable);
}

#[test]
fn a_target_without_cachedir_tag_is_not_a_project() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir.path().join("Cargo.toml"), 5);
    write(&dir.path().join("target/debug/app"), 4000);
    assert!(found(dir.path()).is_empty());
}

#[test]
fn a_target_without_cargo_toml_is_not_a_project() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir.path().join("target/CACHEDIR.TAG"), 10);
    write(&dir.path().join("target/debug/app"), 4000);
    assert!(found(dir.path()).is_empty());
}

#[test]
fn cargo_toml_as_a_folder_does_not_validate_the_target() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("Cargo.toml")).unwrap();
    write(&dir.path().join("target/CACHEDIR.TAG"), 10);
    assert!(found(dir.path()).is_empty());
}

#[test]
fn it_does_not_look_inside_a_cargo_target() {
    let dir = tempfile::tempdir().unwrap();
    cargo_project(dir.path(), "[package]\nname = \"a\"\n");
    // Dentro de target hay otro proyecto de Rust y un node_modules: no se ven.
    cargo_project(
        &dir.path().join("target/debug/build/dep"),
        "[package]\nname = \"b\"\n",
    );
    write(&dir.path().join("target/debug/pkg/node_modules/x.js"), 10);

    let projects = found(dir.path());
    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0].name, "a");
}

#[test]
fn a_target_that_is_not_cargos_is_traversed_like_any_folder() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir.path().join("target/app/package-lock.json"), 1);
    write(&dir.path().join("target/app/node_modules/x.js"), 10);
    let projects = found(dir.path());
    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0].manager, Manager::Npm);
}

#[test]
fn a_hidden_project_folder_is_not_searched_for_targets() {
    let dir = tempfile::tempdir().unwrap();
    cargo_project(&dir.path().join(".hidden/p"), "[package]\nname = \"p\"\n");
    assert!(found(dir.path()).is_empty());
}

#[cfg(unix)]
#[test]
fn a_symlinked_target_is_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let real = tempfile::tempdir().unwrap();
    write(&dir.path().join("Cargo.toml"), 5);
    write(&real.path().join("CACHEDIR.TAG"), 10);
    std::os::unix::fs::symlink(real.path(), dir.path().join("target")).unwrap();
    assert!(found(dir.path()).is_empty());
}

#[test]
fn a_project_with_node_modules_and_target_gives_one_result_for_each() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir.path().join("package-lock.json"), 1);
    write(&dir.path().join("node_modules/x.js"), 100);
    cargo_project(dir.path(), "[package]\nname = \"mixto\"\n");

    let mut managers: Vec<_> = found(dir.path()).iter().map(|p| p.manager).collect();
    managers.sort_by_key(|m| m.name());
    assert_eq!(managers, [Manager::Cargo, Manager::Npm]);
}

#[test]
fn sibling_cargo_projects_are_each_found() {
    let dir = tempfile::tempdir().unwrap();
    cargo_project(&dir.path().join("a"), "[package]\nname = \"a\"\n");
    cargo_project(&dir.path().join("b"), "[package]\nname = \"b\"\n");
    let names: Vec<_> = found(dir.path()).into_iter().map(|p| p.name).collect();
    assert_eq!(names, ["a", "b"]);
}

#[test]
fn last_activity_ignores_what_changes_inside_target() {
    let dir = tempfile::tempdir().unwrap();
    cargo_project(dir.path(), "[package]\nname = \"a\"\n");
    let old = SystemTime::now() - Duration::from_secs(40 * 86_400);
    let set_old = |path: &Path| {
        let file = fs::File::options().write(true).open(path).unwrap();
        file.set_modified(old).unwrap();
    };
    set_old(&dir.path().join("Cargo.toml"));
    // La carpeta del proyecto también cuenta; `target` queda con la fecha de ahora.
    fs::File::open(dir.path())
        .unwrap()
        .set_modified(old)
        .unwrap();
    let project = &found(dir.path())[0];
    let age = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
        - project.last_activity;
    assert!(age >= 39 * 86_400, "la actividad de target cuenta: {age} s");
}

#[test]
fn crate_name_cases() {
    let name_of = |manifest: &str| {
        let dir = tempfile::tempdir().unwrap();
        cargo_project(dir.path(), manifest);
        found(dir.path()).remove(0).name
    };
    let folder = |manifest: &str| {
        let dir = tempfile::tempdir().unwrap();
        let sub = dir.path().join("carpeta");
        cargo_project(&sub, manifest);
        found(dir.path()).remove(0).name
    };
    assert_eq!(name_of("[package]\nname='single'\n"), "single");
    assert_eq!(name_of("[package]\nname   =   \"spaced\"  \n"), "spaced");
    assert_eq!(
        name_of("[package]\nversion = \"1\"\nname = \"later\"\n"),
        "later"
    );
    // Un workspace sin [package]: nombre de la carpeta.
    assert_eq!(folder("[workspace]\nmembers = [\"a\"]\n"), "carpeta");
    // `name.workspace = true` no es un nombre.
    assert_eq!(folder("[package]\nname.workspace = true\n"), "carpeta");
    // `name` en otras secciones.
    assert_eq!(folder("[dependencies]\nname = \"x\"\n"), "carpeta");
    assert_eq!(
        folder("[package]\nversion = \"1\"\n[[bin]]\nname = \"otro\"\n"),
        "carpeta"
    );
    assert_eq!(folder("[package]\nname = \"\"\n"), "carpeta");
    assert_eq!(folder(""), "carpeta");
}

#[test]
fn manager_cargo_has_its_own_name_and_build_dir() {
    assert_eq!(Manager::Cargo.name(), "cargo");
    assert_eq!(Manager::Cargo.build_dir(), "target");
    for manager in [Manager::Npm, Manager::Pnpm, Manager::Yarn, Manager::Unknown] {
        assert_eq!(manager.build_dir(), "node_modules");
    }
}
