//! Orden de las tablas, filtro por antigüedad y cambio de columna.

use std::path::PathBuf;

use gpui_kit::TestAppContext;
use midiskscope_node::{GlobalPackage, Manager, Project, ToolKind};

use super::globals::{sorted_globals, GlobalColumn};
use super::projects::{sorted, ProjectColumn};
use super::tests::open_loaded;
use super::*;

const NOW: i64 = 1_700_000_000;
const DAY: i64 = 86_400;

fn project(name: &str, path: &str, size: u64, last_activity: i64) -> Project {
    Project {
        name: name.into(),
        path: PathBuf::from(path),
        size,
        freeable: size,
        manager: Manager::Npm,
        last_activity,
    }
}

fn sample() -> Vec<Project> {
    vec![
        project("beta", "/b", 200, NOW - 10 * DAY),
        project("Alfa", "/a", 900, NOW - 400 * DAY),
        project("gamma", "/g", 50, NOW - DAY),
    ]
}

fn order(projects: &[Project], sort: ProjectSort) -> Vec<&str> {
    let all = (0..projects.len()).collect();
    (sorted(projects, all, sort).into_iter())
        .map(|i| projects[i].name.as_str())
        .collect()
}

fn by(column: ProjectColumn, descending: bool) -> ProjectSort {
    ProjectSort { column, descending }
}

#[test]
fn projects_default_to_the_biggest_first() {
    assert_eq!(
        order(&sample(), ProjectSort::default()),
        ["Alfa", "beta", "gamma"]
    );
}

#[test]
fn projects_sort_by_size_in_both_directions() {
    let projects = sample();
    assert_eq!(
        order(&projects, by(ProjectColumn::Size, false)),
        ["gamma", "beta", "Alfa"]
    );
}

#[test]
fn projects_sort_by_name_ignoring_case() {
    let projects = sample();
    assert_eq!(
        order(&projects, by(ProjectColumn::Name, false)),
        ["Alfa", "beta", "gamma"]
    );
    assert_eq!(
        order(&projects, by(ProjectColumn::Name, true)),
        ["gamma", "beta", "Alfa"]
    );
}

#[test]
fn descending_activity_shows_the_most_recent_first() {
    let projects = sample();
    assert_eq!(
        order(&projects, by(ProjectColumn::Activity, true)),
        ["gamma", "beta", "Alfa"]
    );
    assert_eq!(
        order(&projects, by(ProjectColumn::Activity, false)),
        ["Alfa", "beta", "gamma"]
    );
}

#[test]
fn ties_keep_the_path_order_in_both_directions() {
    let projects = vec![
        project("z", "/z", 10, NOW),
        project("a", "/a", 10, NOW),
        project("m", "/m", 10, NOW),
    ];
    for descending in [true, false] {
        for column in [ProjectColumn::Size, ProjectColumn::Activity] {
            assert_eq!(order(&projects, by(column, descending)), ["a", "m", "z"]);
        }
    }
}

#[test]
fn sorting_only_returns_the_indices_it_is_given() {
    let projects = sample();
    let sorted = sorted(&projects, vec![2, 0], ProjectSort::default());
    assert_eq!(sorted, [0, 2]);
    assert!(super::projects::sorted(&projects, Vec::new(), ProjectSort::default()).is_empty());
}

fn package(name: &str, size: u64) -> GlobalPackage {
    GlobalPackage {
        name: name.into(),
        version: "1.0.0".into(),
        manager: ToolKind::Npm,
        size,
    }
}

fn global_order(packages: &[GlobalPackage], sort: GlobalSort) -> Vec<&str> {
    (sorted_globals(packages.iter(), sort).into_iter())
        .map(|p| p.name.as_str())
        .collect()
}

#[test]
fn globals_default_to_the_biggest_first() {
    let packages = [package("b", 10), package("a", 30), package("c", 20)];
    assert_eq!(
        global_order(&packages, GlobalSort::default()),
        ["a", "c", "b"]
    );
}

#[test]
fn globals_sort_by_name_ignoring_case() {
    let packages = [package("Zed", 1), package("alpha", 2), package("Beta", 3)];
    let sort = GlobalSort {
        column: GlobalColumn::Name,
        descending: false,
    };
    assert_eq!(global_order(&packages, sort), ["alpha", "Beta", "Zed"]);
    let sort = GlobalSort {
        descending: true,
        ..sort
    };
    assert_eq!(global_order(&packages, sort), ["Zed", "Beta", "alpha"]);
}

#[test]
fn globals_of_the_same_size_are_sorted_by_name() {
    let packages = [package("b", 5), package("a", 5)];
    assert_eq!(global_order(&packages, GlobalSort::default()), ["a", "b"]);
    assert!(global_order(&[], GlobalSort::default()).is_empty());
}

#[test]
fn the_age_filter_keeps_only_projects_older_than_its_days() {
    assert_eq!(Age::All.days(), None);
    assert_eq!(
        Age::ALL.map(|age| age.days()),
        [None, Some(30), Some(90), Some(365)]
    );
    let projects = sample();
    let shown = |age: Age| {
        (projects.iter())
            .filter(|p| age.matches(p, NOW))
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>()
    };
    assert_eq!(shown(Age::All), ["beta", "Alfa", "gamma"]);
    assert_eq!(shown(Age::Month), ["Alfa"]);
    assert_eq!(shown(Age::Year), ["Alfa"]);
    let at_the_limit = project("x", "/x", 1, NOW - 30 * DAY);
    assert!(!Age::Month.matches(&at_the_limit, NOW));
}

#[gpui_kit::test]
fn clicking_a_column_flips_it_and_a_new_column_starts_in_its_natural_order(
    cx: &mut TestAppContext,
) {
    let (env, cx) = open_loaded(cx);
    assert_eq!(
        env.view.read_with(cx, |v, _| v.sort),
        ProjectSort::default()
    );
    env.view
        .update(cx, |v, cx| v.sort_projects(ProjectColumn::Size, cx));
    assert!(!env.view.read_with(cx, |v, _| v.sort.descending));
    env.view
        .update(cx, |v, cx| v.sort_projects(ProjectColumn::Name, cx));
    let sort = env.view.read_with(cx, |v, _| v.sort);
    assert_eq!((sort.column, sort.descending), (ProjectColumn::Name, false));
    env.view
        .update(cx, |v, cx| v.sort_projects(ProjectColumn::Activity, cx));
    let sort = env.view.read_with(cx, |v, _| v.sort);
    assert_eq!(
        (sort.column, sort.descending),
        (ProjectColumn::Activity, true)
    );
}

#[gpui_kit::test]
fn the_visible_rows_follow_the_sort_and_the_filter(cx: &mut TestAppContext) {
    let (env, cx) = open_loaded(cx);
    let names = |cx: &mut gpui_kit::VisualTestContext| {
        cx.update(|_, cx| {
            let view = env.view.read(cx);
            let state = env.state.read(cx);
            (view.visible(cx).into_iter())
                .map(|i| state.node.projects[i].name.clone())
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(names(cx), ["mi-api", "landing", "nuevo"]);
    env.view
        .update(cx, |v, cx| v.sort_projects(ProjectColumn::Name, cx));
    assert_eq!(names(cx), ["landing", "mi-api", "nuevo"]);
    env.view.update(cx, |v, cx| v.set_age(Age::Year, cx));
    assert_eq!(names(cx), ["landing"]);
}

#[gpui_kit::test]
fn the_globals_tab_renders_and_select_all_does_nothing_there(cx: &mut TestAppContext) {
    let (env, cx) = open_loaded(cx);
    env.view.update(cx, |v, cx| {
        v.tab = NodeTab::Globals;
        cx.notify();
    });
    cx.run_until_parked();
    env.view.update(cx, |v, cx| v.select_all(cx));
    env.state
        .read_with(cx, |s, _| assert!(s.node.selected().is_empty()));
}
