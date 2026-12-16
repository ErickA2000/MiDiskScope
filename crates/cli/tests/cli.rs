//! Ejecuta el binario sobre carpetas temporales. El proceso hijo no usa el entorno del equipo:
//! `HOME` y las carpetas XDG apuntan a un `TempDir`, `PATH` está vacío (no se ejecuta npm,
//! pnpm ni docker) y no tiene terminal. Salvo que se pida otro, el idioma es el inglés.

// En Windows el home no sale de `HOME`: estas pruebas no serían herméticas.
#![cfg(unix)]

use std::fs;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use serde_json::Value;
use tempfile::TempDir;

/// Un home falso y una carpeta de trabajo dentro de él.
struct Env {
    home: TempDir,
}

impl Env {
    fn new() -> Self {
        let home = TempDir::new().unwrap();
        fs::create_dir_all(home.path().join(".cache")).unwrap();
        fs::create_dir_all(home.path().join("bin")).unwrap();
        Self { home }
    }

    fn path(&self) -> &Path {
        self.home.path()
    }

    fn run(&self, args: &[&str]) -> Output {
        self.run_in(args, Some("en"))
    }

    /// Con `language` en `MIDISKSCOPE_LANG`; sin él, el de los ajustes de la app.
    fn run_in(&self, args: &[&str], language: Option<&str>) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_midiskscope-cli"));
        command.args(args).env_clear();
        if let Some(language) = language {
            command.env("MIDISKSCOPE_LANG", language);
        }
        command
            .env("HOME", self.path())
            .env("XDG_CACHE_HOME", self.path().join(".cache"))
            .env("XDG_DATA_HOME", self.path().join(".local/share"))
            .env("XDG_CONFIG_HOME", self.path().join(".config"))
            .env("PATH", self.path().join("bin"))
            .stdin(Stdio::null())
            .output()
            .unwrap()
    }
}

fn write(path: impl AsRef<Path>, bytes: usize) {
    let path = path.as_ref();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![b'x'; bytes]).unwrap();
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn json(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|e| panic!("JSON no válido ({e}): {}", stdout(output)))
}

/// Un proyecto de Rust con su `target` y un proyecto npm con `node_modules`.
fn make_projects(root: &Path) {
    write(root.join("rust/Cargo.toml"), 0);
    fs::write(
        root.join("rust/Cargo.toml"),
        "[package]\nname = \"rusty\"\n",
    )
    .unwrap();
    write(root.join("rust/src/main.rs"), 12);
    write(root.join("rust/target/CACHEDIR.TAG"), 10);
    write(root.join("rust/target/debug/app"), 3000);
    write(root.join("web/package.json"), 2);
    write(root.join("web/package-lock.json"), 2);
    write(root.join("web/src/index.js"), 20);
    write(root.join("web/node_modules/dep/index.js"), 2000);
}

#[test]
fn scan_json_reports_sizes_and_children_of_a_folder() {
    let env = Env::new();
    let root = env.path().join("data");
    write(root.join("big/a.bin"), 5000);
    write(root.join("small.txt"), 100);

    let output = env.run(&["scan", root.to_str().unwrap(), "--json", "--top", "1"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let report = json(&output);
    assert_eq!(report["size"], 5100);
    assert_eq!(report["files"], 2);
    assert_eq!(report["dirs"], 1);
    let children = report["children"].as_array().unwrap();
    assert_eq!(children.len(), 1, "--top 1");
    assert_eq!(children[0]["dir"], true);
    assert_eq!(children[0]["size"], 5000);
    assert_eq!(report["largest_files"][0]["size"], 5000);
}

#[test]
fn scan_skip_hidden_leaves_out_hidden_folders_and_files() {
    let env = Env::new();
    let root = env.path().join("data");
    write(root.join(".hidden/big.bin"), 5000);
    write(root.join(".dot.txt"), 50);
    write(root.join("shown/a.txt"), 100);
    let path = root.to_str().unwrap();

    let output = env.run(&["scan", path, "--json", "--skip-hidden"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let report = json(&output);
    assert_eq!(
        (report["size"].clone(), report["files"].clone()),
        (100.into(), 1.into())
    );
    let children = report["children"].as_array().unwrap();
    assert_eq!(children.len(), 1);
    assert!(children[0]["path"].as_str().unwrap().ends_with("shown"));
    assert!(!stdout(&output).contains(".hidden"));
}

#[test]
fn scan_includes_hidden_entries_without_the_flag() {
    let env = Env::new();
    let root = env.path().join("data");
    write(root.join(".hidden/big.bin"), 5000);
    write(root.join("shown/a.txt"), 100);

    let output = env.run(&["scan", root.to_str().unwrap(), "--json"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let report = json(&output);
    assert_eq!(report["size"], 5100);
    assert_eq!(report["files"], 2);
}

#[test]
fn scan_of_a_missing_folder_fails_with_a_message() {
    let env = Env::new();
    let missing = env.path().join("no-existe");
    let output = env.run(&["scan", missing.to_str().unwrap()]);
    assert!(!output.status.success());
    assert!(stderr(&output).starts_with("error:"), "{}", stderr(&output));
    assert!(stdout(&output).is_empty());
}

#[test]
fn scan_without_a_path_scans_the_home_folder() {
    let env = Env::new();
    write(env.path().join("doc.txt"), 321);
    let output = env.run(&["scan", "--json"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(json(&output)["size"], 321);
}

#[test]
fn scan_text_output_names_the_folder() {
    let env = Env::new();
    let root = env.path().join("data");
    write(root.join("a.txt"), 10);
    let output = env.run(&["scan", root.to_str().unwrap()]);
    assert!(output.status.success());
    let root = root.canonicalize().unwrap();
    assert!(stdout(&output).contains(&root.display().to_string()));
}

#[test]
fn projects_json_lists_both_kinds_with_the_folder_to_delete() {
    let env = Env::new();
    let root = env.path().join("work");
    make_projects(&root);

    let output = env.run(&["projects", root.to_str().unwrap(), "--json"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let list = json(&output);
    let list = list.as_array().unwrap();
    assert_eq!(list.len(), 2);
    // De mayor a menor liberable: primero el target de Rust.
    assert_eq!(list[0]["tool"], "cargo");
    assert_eq!(list[0]["name"], "rusty");
    assert_eq!(
        list[0]["folder"],
        root.join("rust/target").to_str().unwrap()
    );
    assert_eq!(list[1]["tool"], "npm");
    assert_eq!(
        list[1]["folder"],
        root.join("web/node_modules").to_str().unwrap()
    );
    assert!(list[0]["freeable"].as_u64().unwrap() >= 3010);
    // Listar no borra nada.
    assert!(root.join("rust/target/debug/app").exists());
    assert!(root.join("web/node_modules/dep/index.js").exists());
}

#[test]
fn projects_older_than_hides_recent_projects() {
    let env = Env::new();
    let root = env.path().join("work");
    make_projects(&root);
    let output = env.run(&[
        "projects",
        root.to_str().unwrap(),
        "--json",
        "--older-than",
        "30",
    ]);
    assert!(output.status.success());
    assert!(json(&output).as_array().unwrap().is_empty());
}

#[test]
fn projects_in_an_empty_folder_say_so() {
    let env = Env::new();
    let root = env.path().join("empty");
    fs::create_dir_all(&root).unwrap();
    let output = env.run(&["projects", root.to_str().unwrap()]);
    assert!(output.status.success());
    assert_eq!(stdout(&output), "No projects found.\n");
}

#[test]
fn projects_delete_without_terminal_and_without_yes_fails_and_keeps_everything() {
    let env = Env::new();
    let root = env.path().join("work");
    make_projects(&root);

    let output = env.run(&[
        "projects",
        root.to_str().unwrap(),
        "--delete",
        "--all",
        "--permanent",
    ]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("--yes"), "{}", stderr(&output));
    assert!(root.join("rust/target/debug/app").exists());
    assert!(root.join("web/node_modules/dep/index.js").exists());
}

#[test]
fn projects_delete_with_yes_and_permanent_removes_only_the_build_folders() {
    let env = Env::new();
    let root = env.path().join("work");
    make_projects(&root);

    let output = env.run(&[
        "projects",
        root.to_str().unwrap(),
        "--delete",
        "--all",
        "--yes",
        "--permanent",
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("Deleted 2 folders"),
        "{}",
        stdout(&output)
    );
    assert!(!root.join("rust/target").exists());
    assert!(!root.join("web/node_modules").exists());
    for kept in [
        "rust/Cargo.toml",
        "rust/src/main.rs",
        "web/package.json",
        "web/package-lock.json",
        "web/src/index.js",
    ] {
        assert!(root.join(kept).exists(), "{kept}");
    }
}

#[test]
fn projects_delete_without_a_filter_lists_warns_and_keeps_everything() {
    let env = Env::new();
    let root = env.path().join("work");
    make_projects(&root);

    let output = env.run(&[
        "projects",
        root.to_str().unwrap(),
        "--delete",
        "--yes",
        "--permanent",
    ]);
    assert!(!output.status.success());
    assert!(
        stdout(&output).contains("node_modules"),
        "{}",
        stdout(&output)
    );
    assert!(stderr(&output).contains("--all"), "{}", stderr(&output));
    assert!(root.join("rust/target/debug/app").exists());
    assert!(root.join("web/node_modules/dep/index.js").exists());
}

#[test]
fn projects_delete_with_older_than_keeps_the_recent_ones() {
    let env = Env::new();
    let root = env.path().join("work");
    make_projects(&root);
    let output = env.run(&[
        "projects",
        root.to_str().unwrap(),
        "--delete",
        "--yes",
        "--permanent",
        "--older-than",
        "30",
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("Nothing to delete."));
    assert!(root.join("rust/target").exists());
    assert!(root.join("web/node_modules").exists());
}

#[test]
fn clean_run_with_an_unknown_rule_fails_without_deleting() {
    let env = Env::new();
    write(env.path().join(".cache/pip/http/a"), 100);
    let output = env.run(&["clean", "run", "regla-inexistente", "--yes", "--permanent"]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("regla-inexistente"),
        "{}",
        stderr(&output)
    );
    assert!(env.path().join(".cache/pip/http/a").exists());
}

#[test]
fn clean_list_json_finds_the_dev_tool_caches_of_the_fake_home() {
    let env = Env::new();
    write(env.path().join(".cache/pip/http/a"), 100);
    write(env.path().join(".cargo/registry/cache/idx/a.crate"), 200);
    write(env.path().join(".cargo/bin/cargo"), 9999);

    let output = env.run(&["clean", "list", "--json"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let rules = json(&output);
    let size = |id: &str| {
        rules
            .as_array()
            .unwrap()
            .iter()
            .find(|rule| rule["id"] == id)
            .map(|rule| rule["size"].as_u64().unwrap())
    };
    assert_eq!(size("pip-cache"), Some(100));
    assert_eq!(size("cargo-cache"), Some(200));
    assert_eq!(size("uv-cache"), None);
}

#[test]
fn clean_run_without_yes_and_without_terminal_deletes_nothing() {
    let env = Env::new();
    write(env.path().join(".cache/pip/http/a"), 100);
    let output = env.run(&["clean", "run", "pip-cache", "--permanent"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("--yes"), "{}", stderr(&output));
    assert!(env.path().join(".cache/pip/http/a").exists());
}

#[test]
fn clean_run_with_yes_and_permanent_cleans_only_the_chosen_rule_in_the_fake_home() {
    let env = Env::new();
    write(env.path().join(".cache/pip/http/a"), 100);
    write(env.path().join(".cargo/registry/cache/idx/a.crate"), 200);

    let output = env.run(&["clean", "run", "pip-cache", "--yes", "--permanent"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(!env.path().join(".cache/pip/http").exists());
    assert!(env
        .path()
        .join(".cargo/registry/cache/idx/a.crate")
        .exists());
}

#[test]
fn unknown_subcommand_and_missing_arguments_exit_with_an_error() {
    let env = Env::new();
    for args in [&["uninstall"][..], &["clean"][..], &[][..]] {
        let output = env.run(args);
        assert!(!output.status.success(), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
    }
}

#[test]
fn help_and_version_succeed() {
    let env = Env::new();
    let help = env.run(&["--help"]);
    assert!(help.status.success());
    for command in ["scan", "clean", "apps", "docker", "projects"] {
        assert!(stdout(&help).contains(command), "{command}");
    }
    assert!(env.run(&["--version"]).status.success());
}

#[test]
fn the_language_comes_from_the_variable_or_the_settings_of_the_app() {
    let env = Env::new();
    let root = env.path().join("empty");
    fs::create_dir_all(&root).unwrap();
    let args = ["projects", root.to_str().unwrap()];
    let output = env.run_in(&args, Some("es"));
    assert_eq!(stdout(&output), "No se encontraron proyectos.\n");

    let settings = env.path().join(".config/midiskscope/settings.json");
    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    fs::write(&settings, r#"{"language": "spanish"}"#).unwrap();
    assert_eq!(
        stdout(&env.run_in(&args, None)),
        "No se encontraron proyectos.\n"
    );
    assert_eq!(
        stdout(&env.run_in(&args, Some("en"))),
        "No projects found.\n"
    );

    fs::write(&settings, r#"{"language": "english"}"#).unwrap();
    assert_eq!(stdout(&env.run_in(&args, None)), "No projects found.\n");
}

#[test]
fn the_help_is_translated() {
    let env = Env::new();
    let output = env.run_in(&["projects", "--help"], Some("es"));
    let help = stdout(&output);
    assert!(help.contains("Uso:"), "{help}");
    assert!(help.contains("Opciones"), "{help}");
    assert!(help.contains("Solo los proyectos sin cambios"), "{help}");
    let help = stdout(&env.run(&["projects", "--help"]));
    assert!(
        help.contains("Usage:") && help.contains("Only projects without"),
        "{help}"
    );
}
