//! Proyectos de Rust en Node: el plan borra `target`, no `node_modules`.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::TestAppContext;
use midiskscope_cleaner::DeleteMode;
use midiskscope_node::{Manager, Project};

use super::{load, new_state, wait_until};
use crate::state::node::fake::{now, tools, FakeToolchain};

fn crate_project(name: &str) -> Project {
    Project {
        name: name.into(),
        path: PathBuf::from("/fake").join(name),
        size: 900,
        freeable: 900,
        manager: Manager::Cargo,
        last_activity: now(),
    }
}

#[gpui_kit::test]
fn the_plan_of_a_cargo_project_is_its_target_folder(cx: &mut TestAppContext) {
    let toolchain = Arc::new(FakeToolchain::new(tools(), vec![crate_project("mi-crate")]));
    let state = new_state(cx, toolchain, "/fake");
    load(cx, &state);
    state.update(cx, |s, cx| {
        s.set_node_selected(PathBuf::from("/fake/mi-crate/target"), true, cx)
    });

    let plan = state.read_with(cx, |s, _| s.node_plan());
    assert_eq!(plan.items.len(), 1);
    assert_eq!(plan.items[0].path, PathBuf::from("/fake/mi-crate/target"));
    assert_eq!(plan.items[0].size, 900);
}

#[gpui_kit::test]
fn deleting_a_cargo_project_removes_target_and_keeps_the_sources(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let project = root.join("mi-crate");
    fs::create_dir_all(project.join("target/debug")).unwrap();
    fs::write(project.join("target/debug/app"), b"x").unwrap();
    fs::create_dir_all(project.join("src")).unwrap();
    fs::write(project.join("src/main.rs"), b"fn main() {}").unwrap();
    fs::write(
        project.join("Cargo.toml"),
        b"[package]\nname = \"mi-crate\"\n",
    )
    .unwrap();

    let toolchain = Arc::new(FakeToolchain::new(tools(), vec![crate_project("mi-crate")]));
    let state = new_state(cx, toolchain, root.to_str().unwrap());
    load(cx, &state);
    state.update(cx, |s, cx| {
        s.set_node_selected(project.join("target"), true, cx)
    });
    let plan = state.read_with(cx, |s, _| s.node_plan());
    state.update(cx, |s, cx| s.delete(plan, DeleteMode::Permanent, cx));
    wait_until(cx, &state, |s| s.node.projects.is_empty());

    assert!(!project.join("target").exists());
    assert!(project.join("src/main.rs").exists());
    assert!(project.join("Cargo.toml").exists());
    state.read_with(cx, |s, _| assert!(s.node.selected().is_empty()));
}

/// Un proyecto con `node_modules` y `target` sale dos veces: cada fila se marca por separado.
#[gpui_kit::test]
fn node_modules_and_target_of_one_project_are_selected_separately(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("mixto");
    fs::create_dir_all(project.join("node_modules/x")).unwrap();
    fs::create_dir_all(project.join("target/debug")).unwrap();
    let both = vec![
        Project {
            manager: Manager::Npm,
            path: project.clone(),
            ..crate_project("mixto")
        },
        Project {
            path: project.clone(),
            ..crate_project("mixto")
        },
    ];
    let toolchain = Arc::new(FakeToolchain::new(tools(), both));
    let state = new_state(cx, toolchain, dir.path().to_str().unwrap());
    load(cx, &state);
    state.update(cx, |s, cx| {
        s.set_node_selected(project.join("target"), true, cx)
    });
    state.read_with(cx, |s, _| {
        assert!(s.node.is_selected(&project.join("target")));
        assert!(!s.node.is_selected(&project.join("node_modules")));
        let plan = s.node_plan();
        assert_eq!(plan.items.len(), 1);
        assert_eq!(plan.items[0].path, project.join("target"));
    });

    let plan = state.read_with(cx, |s, _| s.node_plan());
    state.update(cx, |s, cx| s.delete(plan, DeleteMode::Permanent, cx));
    wait_until(cx, &state, |s| s.node.projects.len() == 1);
    state.read_with(cx, |s, _| {
        assert_eq!(s.node.projects[0].manager, Manager::Npm);
        assert!(s.node.selected().is_empty());
    });
    assert!(!project.join("target").exists());
    assert!(project.join("node_modules/x").exists());
}
