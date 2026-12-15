use std::path::PathBuf;

use midiskscope_node::{GlobalPackage, Manager, Project, Store, Tool, ToolKind, Tools};

const DAY: i64 = 86_400;
const NOW: i64 = 1_700_000_000;

fn project(last_activity: i64) -> Project {
    Project {
        name: "p".into(),
        path: PathBuf::from("/p"),
        size: 10,
        freeable: 5,
        manager: Manager::Npm,
        last_activity,
    }
}

fn package(name: &str, manager: ToolKind, size: u64) -> GlobalPackage {
    GlobalPackage {
        name: name.into(),
        version: "1.0.0".into(),
        manager,
        size,
    }
}

fn tool(kind: ToolKind, globals: Vec<GlobalPackage>) -> Tool {
    Tool {
        kind,
        version: None,
        cache: Some(Store {
            path: PathBuf::from("/cache"),
            size: 1,
        }),
        globals,
    }
}

#[test]
fn a_project_is_older_only_after_the_whole_number_of_days() {
    let exactly = project(NOW - 30 * DAY);
    assert!(!exactly.is_older_than(30, NOW));
    assert!(project(NOW - 30 * DAY - 1).is_older_than(30, NOW));
    assert!(!project(NOW - 30 * DAY + 1).is_older_than(30, NOW));
}

#[test]
fn a_project_changed_in_the_future_is_never_older() {
    assert!(!project(NOW + 5 * DAY).is_older_than(0, NOW));
}

#[test]
fn zero_days_makes_any_past_change_older() {
    assert!(project(NOW - 1).is_older_than(0, NOW));
    assert!(!project(NOW).is_older_than(0, NOW));
}

#[test]
fn node_modules_hangs_from_the_project_folder() {
    assert_eq!(
        project(0).node_modules(),
        PathBuf::from("/p").join("node_modules")
    );
}

#[test]
fn globals_of_both_tools_come_npm_first() {
    let tools = Tools {
        node: None,
        npm: Some(tool(ToolKind::Npm, vec![package("a", ToolKind::Npm, 1)])),
        pnpm: Some(tool(ToolKind::Pnpm, vec![package("b", ToolKind::Pnpm, 2)])),
    };
    let names: Vec<_> = tools.globals().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["a", "b"]);
}

#[test]
fn globals_skip_a_missing_tool_and_default_tools_have_none() {
    let only_pnpm = Tools {
        pnpm: Some(tool(ToolKind::Pnpm, vec![package("b", ToolKind::Pnpm, 2)])),
        ..Tools::default()
    };
    assert_eq!(only_pnpm.globals().count(), 1);
    assert_eq!(Tools::default().globals().count(), 0);
}

#[test]
fn get_returns_the_tool_of_each_kind() {
    let tools = Tools {
        npm: Some(tool(ToolKind::Npm, vec![])),
        ..Tools::default()
    };
    assert_eq!(
        tools.get(ToolKind::Npm).map(|t| t.kind),
        Some(ToolKind::Npm)
    );
    assert!(tools.get(ToolKind::Pnpm).is_none());
}

#[test]
fn globals_size_adds_every_package_and_is_zero_without_any() {
    let with = tool(
        ToolKind::Npm,
        vec![
            package("a", ToolKind::Npm, 20),
            package("b", ToolKind::Npm, 10),
        ],
    );
    assert_eq!(with.globals_size(), 30);
    assert_eq!(tool(ToolKind::Npm, vec![]).globals_size(), 0);
}

#[test]
fn every_tool_has_its_official_clean_command() {
    assert_eq!(ToolKind::Npm.clean_command(), "npm cache clean --force");
    assert_eq!(ToolKind::Pnpm.clean_command(), "pnpm store prune");
    assert_eq!(ToolKind::ALL, [ToolKind::Npm, ToolKind::Pnpm]);
    assert_eq!(Manager::Unknown.name(), "—");
}
