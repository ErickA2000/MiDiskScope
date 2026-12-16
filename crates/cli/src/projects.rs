//! `projects`: carpetas `node_modules` y `target` de Rust, y su borrado.

use std::path::PathBuf;

use clap::Args;
use midiskscope_cleaner::{execute, preview, CleanItem, CleanReport, DeleteMode};
use midiskscope_core::{CancelToken, ProtectedPaths};
use midiskscope_node::{find_projects, global_roots, Project, SearchEvent};
use serde_json::{json, Value};

use crate::app_settings::ToolPaths;
use crate::output::{self, days_ago, size, Table};
use crate::text::{t, tr};
use crate::{Common, Deletion};

#[derive(Args, Debug)]
pub struct ProjectsArgs {
    /// Folder to search (default: the home folder).
    pub path: Option<PathBuf>,
    /// Only projects without changes for more than this many days.
    #[arg(long, value_name = "DAYS")]
    pub older_than: Option<u32>,
    /// Delete the node_modules / target folder of every project listed. Needs
    /// --older-than or --all.
    #[arg(long)]
    pub delete: bool,
    /// With --delete: delete in every project found, whatever its age.
    #[arg(long, requires = "delete")]
    pub all: bool,
    #[command(flatten)]
    pub deletion: Deletion,
    #[command(flatten)]
    pub common: Common,
}

/// `--delete` sin filtro borraría todos los proyectos encontrados: hace falta pedirlo con
/// `--all` o acotarlo con `--older-than`.
pub fn check_filter(args: &ProjectsArgs) -> crate::Result {
    if args.delete && !args.all && args.older_than.is_none() {
        return Err(crate::Failure(t("projects-needs-filter")));
    }
    Ok(())
}

pub fn run(args: &ProjectsArgs, cancel: &CancelToken) -> crate::Result {
    let root = match &args.path {
        Some(path) => path.clone(),
        None => crate::home()?,
    };
    let mut projects = Vec::new();
    find_projects(
        &root,
        &global_roots(&ToolPaths::load().programs()),
        cancel,
        &mut |event| match event {
            SearchEvent::Visiting(dir) => output::progress(&dir.display().to_string()),
            SearchEvent::Found(project) => projects.push(project),
        },
    );
    output::progress_done();
    let now = output::now();
    let projects = filter(projects, args.older_than, now);
    if args.common.json {
        let list = projects.iter().map(project_json).collect();
        println!("{:#}", Value::Array(list));
    } else {
        print!("{}", table(&projects, now));
    }
    if cancel.is_cancelled() {
        // La búsqueda no terminó: no se borra nada de una lista a medias.
        return Err(crate::Failure::cancelled());
    }
    check_filter(args)?;
    if args.delete {
        delete(&projects, args.deletion, cancel)?;
    }
    Ok(())
}

/// Los más antiguos que `older_than` días, de mayor a menor.
pub fn filter(projects: Vec<Project>, older_than: Option<u32>, now: i64) -> Vec<Project> {
    let mut projects: Vec<_> = (projects.into_iter())
        .filter(|p| older_than.is_none_or(|days| p.is_older_than(days, now)))
        .collect();
    projects.sort_by(|a, b| {
        b.freeable
            .cmp(&a.freeable)
            .then_with(|| a.path.cmp(&b.path))
    });
    projects
}

pub fn table(projects: &[Project], now: i64) -> String {
    if projects.is_empty() {
        return format!("{}\n", t("projects-none"));
    }
    let mut table = Table::new(&[
        ("col-size", true),
        ("col-frees", true),
        ("col-tool", false),
        ("col-days", true),
        ("col-name", false),
        ("col-folder", false),
    ]);
    for project in projects {
        table.row(vec![
            size(project.size),
            size(project.freeable),
            project.manager.name().into(),
            days_ago(project.last_activity, now).to_string(),
            project.name.clone(),
            project.build_dir().display().to_string(),
        ]);
    }
    let total: u64 = projects.iter().map(|p| p.freeable).sum();
    let free = tr("projects-can-free", [("size", size(total).into())]);
    format!("{}\n{free}\n", table.render())
}

fn project_json(project: &Project) -> Value {
    json!({
        "name": project.name,
        "path": project.path,
        "folder": project.build_dir(),
        "tool": project.manager.name(),
        "size": project.size,
        "freeable": project.freeable,
        "last_activity": project.last_activity,
    })
}

/// Lo que se borra: solo la carpeta `node_modules` o `target` de cada proyecto.
pub fn items(projects: &[Project]) -> Vec<CleanItem> {
    (projects.iter())
        .map(|project| CleanItem {
            path: project.build_dir(),
            size: project.freeable,
        })
        .collect()
}

fn delete(projects: &[Project], deletion: Deletion, cancel: &CancelToken) -> crate::Result {
    let protected = ProtectedPaths::for_this_system();
    let plan = preview(items(projects), &protected);
    if !plan.excluded.is_empty() {
        let n = plan.excluded.len();
        eprintln!("{}", tr("protected-skipped", [("n", n.into())]));
    }
    if plan.items.is_empty() {
        println!("{}", t("projects-nothing"));
        return Ok(());
    }
    let mode = if deletion.permanent {
        DeleteMode::Permanent
    } else {
        DeleteMode::ToTrash
    };
    let key = match mode {
        DeleteMode::ToTrash => "projects-ask-trash",
        DeleteMode::Permanent => "projects-ask-permanent",
    };
    let question = tr(
        key,
        [
            ("n", plan.items.len().into()),
            ("size", size(plan.total_size()).into()),
        ],
    );
    if !output::confirm_deletion(&question, deletion.yes)? || cancel.is_cancelled() {
        println!("{}", t("cancelled"));
        return Ok(());
    }
    let report = execute(plan, mode, &protected, cancel);
    print!("{}", summary(&report));
    if cancel.is_cancelled() {
        return Err(crate::Failure::cancelled());
    }
    Ok(())
}

pub fn summary(report: &CleanReport) -> String {
    let mut text = tr(
        "projects-deleted",
        [
            ("n", report.done.len().into()),
            ("size", size(report.done_size()).into()),
        ],
    );
    text.push('\n');
    for failure in &report.failed {
        let path = failure.item.path.display().to_string();
        let reason = format!("{:?}", failure.reason);
        text.push_str(&tr(
            "failed-item",
            [("path", path.into()), ("reason", reason.into())],
        ));
        text.push('\n');
    }
    text
}

#[cfg(test)]
mod tests {
    use std::fs;

    use midiskscope_node::Manager;

    use super::*;

    fn project(name: &str, manager: Manager, freeable: u64, last_activity: i64) -> Project {
        Project {
            name: name.into(),
            path: PathBuf::from("/p").join(name),
            size: freeable * 2,
            freeable,
            manager,
            last_activity,
        }
    }

    #[test]
    fn filters_by_age_and_sorts_by_what_they_free() {
        let now = 1_000 * 86_400;
        let projects = vec![
            project("new", Manager::Npm, 500, now),
            project("old", Manager::Cargo, 100, now - 100 * 86_400),
            project("older", Manager::Pnpm, 300, now - 400 * 86_400),
        ];
        let names = |p: Vec<Project>| p.into_iter().map(|p| p.name).collect::<Vec<_>>();
        assert_eq!(
            names(filter(projects.clone(), None, now)),
            ["new", "older", "old"]
        );
        assert_eq!(
            names(filter(projects.clone(), Some(90), now)),
            ["older", "old"]
        );
        assert_eq!(names(filter(projects, Some(365), now)), ["older"]);
    }

    #[test]
    fn deletes_only_the_build_folder_of_each_project() {
        let projects = [
            project("web", Manager::Npm, 1, 0),
            project("tool", Manager::Cargo, 2, 0),
        ];
        let items = items(&projects);
        assert_eq!(items[0].path, PathBuf::from("/p/web/node_modules"));
        assert_eq!(items[1].path, PathBuf::from("/p/tool/target"));
        assert_eq!(items[1].size, 2);
    }

    #[test]
    fn the_table_shows_the_tool_and_the_folder() {
        let text = table(&[project("tool", Manager::Cargo, 2048, 0)], 3 * 86_400);
        let row = text.lines().nth(1).unwrap();
        assert!(
            row.contains("cargo") && row.ends_with("/p/tool/target"),
            "{text}"
        );
        assert!(text.contains(" 3 "), "{text}");
        assert_eq!(table(&[], 0), "No projects found.\n");
        assert_eq!(project_json(&projects_one())["tool"], "cargo");
    }

    fn parse(args: &[&str]) -> ProjectsArgs {
        use clap::Parser;
        #[derive(Parser)]
        struct Wrapper {
            #[command(flatten)]
            args: ProjectsArgs,
        }
        let argv = std::iter::once("projects").chain(args.iter().copied());
        Wrapper::try_parse_from(argv).unwrap().args
    }

    #[test]
    fn a_cancelled_search_deletes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("app");
        fs::create_dir_all(root.join("target/debug")).unwrap();
        fs::write(root.join("Cargo.toml"), "[package]\nname = \"app\"\n").unwrap();
        fs::write(root.join("target/CACHEDIR.TAG"), "Signature").unwrap();
        let path = dir.path().to_str().unwrap();
        let args = parse(&[path, "--delete", "--all", "--yes", "--permanent"]);
        let cancel = CancelToken::new();
        cancel.cancel();
        let failure = run(&args, &cancel).unwrap_err();
        assert_eq!(failure.0, crate::Failure::cancelled().0);
        assert!(root.join("target/debug").exists());
    }

    #[test]
    fn delete_needs_an_age_filter_or_all() {
        assert!(check_filter(&parse(&["--delete", "--yes"])).is_err());
        assert!(check_filter(&parse(&["--delete", "--older-than", "90"])).is_ok());
        assert!(check_filter(&parse(&["--delete", "--all"])).is_ok());
        assert!(
            check_filter(&parse(&[])).is_ok(),
            "listar no necesita filtro"
        );
        assert!(check_filter(&parse(&["--older-than", "30"])).is_ok());
    }

    fn projects_one() -> Project {
        project("tool", Manager::Cargo, 1, 0)
    }

    #[test]
    fn a_real_deletion_removes_the_folder_and_keeps_the_project() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("app");
        fs::create_dir_all(root.join("target/debug")).unwrap();
        fs::write(root.join("Cargo.toml"), "[package]\nname = \"app\"\n").unwrap();
        fs::write(root.join("target/CACHEDIR.TAG"), "Signature").unwrap();
        let mut found = Vec::new();
        find_projects(dir.path(), &[], &CancelToken::new(), &mut |event| {
            if let SearchEvent::Found(project) = event {
                found.push(project);
            }
        });
        assert_eq!(found.len(), 1);
        let protected = ProtectedPaths::for_this_system();
        let plan = preview(items(&found), &protected);
        let report = execute(plan, DeleteMode::Permanent, &protected, &CancelToken::new());
        assert!(summary(&report).starts_with("Deleted 1 folders"));
        assert!(!root.join("target").exists());
        assert!(root.join("Cargo.toml").exists());
    }
}
