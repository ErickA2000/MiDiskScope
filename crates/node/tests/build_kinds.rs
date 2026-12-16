//! Carpetas de compilación y de dependencias de Python, Gradle, Next.js, dist y vendor (E2):
//! solo se devuelven con su señal y, sin ella, se sigue recorriendo dentro.

use std::fs;
use std::path::Path;

use midiskscope_core::CancelToken;
use midiskscope_node::{find_projects, Manager, Project, SearchEvent};

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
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

fn only(root: &Path) -> Project {
    let mut projects = found(root);
    assert_eq!(projects.len(), 1, "{projects:?}");
    projects.remove(0)
}

fn dir_name(root: &Path) -> String {
    root.file_name().unwrap().to_string_lossy().into_owned()
}

// --- Python ---

#[test]
fn a_dot_venv_with_pyvenv_cfg_is_found_even_though_it_is_hidden() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir.path().join(".venv/pyvenv.cfg"), "home = /usr/bin");
    write(&dir.path().join(".venv/lib/x.py"), &"x".repeat(3000));
    let project = only(dir.path());
    assert_eq!(project.manager, Manager::Venv { hidden: true });
    assert_eq!(project.build_dir(), dir.path().join(".venv"));
    assert_eq!(project.name, dir_name(dir.path()));
    assert!(project.size >= 3000);
}

#[test]
fn a_venv_with_pyvenv_cfg_is_found() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir.path().join("venv/pyvenv.cfg"), "home = /usr/bin");
    let project = only(dir.path());
    assert_eq!(project.manager, Manager::Venv { hidden: false });
    assert_eq!(project.build_dir(), dir.path().join("venv"));
}

#[test]
fn a_venv_without_pyvenv_cfg_is_not_found_and_is_searched_inside() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir.path().join("venv/readme.txt"), "mine");
    write(&dir.path().join(".venv/lib/a.py"), "x");
    write(&dir.path().join("venv/app/target/CACHEDIR.TAG"), "x");
    write(&dir.path().join("venv/app/Cargo.toml"), "");
    write(&dir.path().join("venv/app/target/debug/a"), "xx");
    let project = only(dir.path());
    assert_eq!(project.manager, Manager::Cargo);
    assert_eq!(project.path, dir.path().join("venv/app"));
}

#[test]
fn a_pycache_with_only_pyc_files_is_found() {
    let dir = tempfile::tempdir().unwrap();
    write(
        &dir.path().join("pkg/__pycache__/a.cpython-312.pyc"),
        "bytecode",
    );
    write(
        &dir.path().join("pkg/__pycache__/b.cpython-312.pyc"),
        "bytecode",
    );
    let project = only(dir.path());
    assert_eq!(project.manager, Manager::PyCache);
    assert_eq!(project.path, dir.path().join("pkg"));
    assert_eq!(project.build_dir(), dir.path().join("pkg/__pycache__"));
    assert_eq!(project.name, "pkg");
}

#[test]
fn a_pycache_with_another_kind_of_file_is_not_found() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir.path().join("pkg/__pycache__/a.pyc"), "bytecode");
    write(&dir.path().join("pkg/__pycache__/notes.txt"), "mine");
    assert!(found(dir.path()).is_empty());
}

#[test]
fn an_empty_pycache_or_one_with_a_subfolder_is_not_found() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("a/__pycache__")).unwrap();
    write(&dir.path().join("b/__pycache__/sub/x.pyc"), "bytecode");
    assert!(found(dir.path()).is_empty());
}

// --- Gradle ---

#[test]
fn a_gradle_build_is_found_with_build_gradle_and_output_folders() {
    for script in ["build.gradle", "build.gradle.kts"] {
        for sub in ["tmp", "intermediates", "classes"] {
            let dir = tempfile::tempdir().unwrap();
            write(&dir.path().join(script), "plugins {}");
            write(&dir.path().join("build").join(sub).join("x.class"), "cafe");
            let project = only(dir.path());
            assert_eq!(project.manager, Manager::Gradle, "{script} {sub}");
            assert_eq!(project.build_dir(), dir.path().join("build"));
            assert_eq!(project.name, dir_name(dir.path()));
        }
    }
}

#[test]
fn a_build_without_gradle_script_or_output_folders_is_not_found() {
    let dir = tempfile::tempdir().unwrap();
    // Sin script de Gradle.
    write(&dir.path().join("a/build/classes/x.class"), "cafe");
    // Con script, pero sin carpetas de salida de Gradle.
    write(&dir.path().join("b/build.gradle"), "");
    write(&dir.path().join("b/build/output.txt"), "mine");
    // Las carpetas de salida son archivos, no carpetas.
    write(&dir.path().join("c/build.gradle"), "");
    write(&dir.path().join("c/build/classes"), "file");
    assert!(found(dir.path()).is_empty());
}

// --- Next.js ---

#[test]
fn a_next_folder_is_found_with_build_id_or_build_manifest() {
    for signal in ["BUILD_ID", "build-manifest.json"] {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("package.json"), r#"{"name": "web-app"}"#);
        write(&dir.path().join(".next").join(signal), "x");
        let project = only(dir.path());
        assert_eq!(project.manager, Manager::Next, "{signal}");
        assert_eq!(project.name, "web-app");
        assert_eq!(project.build_dir(), dir.path().join(".next"));
    }
}

#[test]
fn a_next_folder_without_package_json_or_signal_is_not_found() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir.path().join("a/.next/BUILD_ID"), "x");
    write(&dir.path().join("b/package.json"), "{}");
    write(&dir.path().join("b/.next/cache/x"), "x");
    assert!(found(dir.path()).is_empty());
}

// --- dist ---

#[test]
fn a_dist_folder_is_found_when_gitignore_ignores_it_in_any_form() {
    for line in ["dist", "dist/", "/dist", "/dist/", "  dist/  "] {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("package.json"), r#"{"name": "lib"}"#);
        write(
            &dir.path().join(".gitignore"),
            &format!("node_modules\n{line}\n"),
        );
        write(&dir.path().join("dist/index.js"), "x");
        let project = only(dir.path());
        assert_eq!(project.manager, Manager::Dist, "{line:?}");
        assert_eq!(project.name, "lib");
        assert_eq!(project.build_dir(), dir.path().join("dist"));
    }
}

#[test]
fn a_dist_folder_without_its_signals_is_not_found() {
    let dir = tempfile::tempdir().unwrap();
    // Sin .gitignore.
    write(&dir.path().join("a/package.json"), "{}");
    write(&dir.path().join("a/dist/x.js"), "x");
    // .gitignore sin esa línea (solo parecida).
    write(&dir.path().join("b/package.json"), "{}");
    write(
        &dir.path().join("b/.gitignore"),
        "mydist\ndist/*\n#dist\n*.dist\n",
    );
    write(&dir.path().join("b/dist/x.js"), "x");
    // Sin package.json.
    write(&dir.path().join("c/.gitignore"), "dist\n");
    write(&dir.path().join("c/dist/x.js"), "x");
    assert!(found(dir.path()).is_empty());
}

// --- vendor ---

#[test]
fn a_composer_vendor_is_found_with_installed_json() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir.path().join("composer.json"), "{}");
    write(&dir.path().join("vendor/composer/installed.json"), "{}");
    write(&dir.path().join("vendor/acme/lib.php"), "<?php");
    let project = only(dir.path());
    assert_eq!(project.manager, Manager::Composer);
    assert_eq!(project.build_dir(), dir.path().join("vendor"));
    assert_eq!(project.name, dir_name(dir.path()));
}

#[test]
fn a_vendor_with_composer_json_but_no_installed_json_is_not_found() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir.path().join("composer.json"), "{}");
    write(&dir.path().join("vendor/lib.php"), "<?php");
    // Con composer.json no se le toma por la de Go aunque tenga modules.txt y go.mod.
    write(&dir.path().join("go.mod"), "module x");
    write(&dir.path().join("vendor/modules.txt"), "# x");
    assert!(found(dir.path()).is_empty());
}

#[test]
fn a_go_vendor_is_found_with_go_mod_and_modules_txt() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir.path().join("go.mod"), "module example.com/x");
    write(&dir.path().join("vendor/modules.txt"), "# example.com/y v1");
    write(&dir.path().join("vendor/example.com/y/y.go"), "package y");
    let project = only(dir.path());
    assert_eq!(project.manager, Manager::GoVendor);
    assert_eq!(project.build_dir(), dir.path().join("vendor"));
    assert_eq!(project.name, dir_name(dir.path()));
}

#[test]
fn a_go_vendor_without_go_mod_or_modules_txt_is_not_found() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir.path().join("a/vendor/modules.txt"), "# x");
    write(&dir.path().join("b/go.mod"), "module x");
    write(&dir.path().join("b/vendor/y.go"), "package y");
    assert!(found(dir.path()).is_empty());
}

#[test]
fn a_rejected_folder_is_searched_inside_for_projects() {
    let dir = tempfile::tempdir().unwrap();
    // `dist` sin señal que contiene un proyecto con node_modules.
    write(
        &dir.path().join("dist/app/package.json"),
        r#"{"name":"inner"}"#,
    );
    write(&dir.path().join("dist/app/node_modules/x/i.js"), "x");
    let projects = found(dir.path());
    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0].name, "inner");
}

#[test]
fn a_found_build_folder_is_not_searched_inside() {
    let dir = tempfile::tempdir().unwrap();
    write(&dir.path().join(".venv/pyvenv.cfg"), "x");
    write(&dir.path().join(".venv/lib/node_modules/y/i.js"), "x");
    let projects = found(dir.path());
    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0].manager, Manager::Venv { hidden: true });
}

#[test]
fn every_new_manager_has_its_own_name_and_build_dir() {
    let all = [
        (Manager::Venv { hidden: true }, "venv", ".venv"),
        (Manager::Venv { hidden: false }, "venv", "venv"),
        (Manager::PyCache, "python", "__pycache__"),
        (Manager::Gradle, "gradle", "build"),
        (Manager::Next, "next", ".next"),
        (Manager::Dist, "dist", "dist"),
        (Manager::Composer, "composer", "vendor"),
        (Manager::GoVendor, "go", "vendor"),
        (Manager::Cargo, "cargo", "target"),
        (Manager::Npm, "npm", "node_modules"),
        (Manager::Unknown, "—", "node_modules"),
    ];
    for (manager, name, build_dir) in all {
        assert_eq!(manager.name(), name);
        assert_eq!(manager.build_dir(), build_dir);
    }
}

#[test]
fn project_names_come_from_package_json_for_next_and_dist_and_from_the_folder_otherwise() {
    let dir = tempfile::tempdir().unwrap();
    // Next sin `name` en package.json: la carpeta.
    write(&dir.path().join("web/package.json"), "{}");
    write(&dir.path().join("web/.next/BUILD_ID"), "x");
    // Python: aunque haya package.json, se usa la carpeta.
    write(&dir.path().join("py/package.json"), r#"{"name":"ignored"}"#);
    write(&dir.path().join("py/.venv/pyvenv.cfg"), "x");
    let projects = found(dir.path());
    let name_of = |manager| {
        projects
            .iter()
            .find(|p| p.manager == manager)
            .unwrap()
            .name
            .clone()
    };
    assert_eq!(name_of(Manager::Next), "web");
    assert_eq!(name_of(Manager::Venv { hidden: true }), "py");
}
