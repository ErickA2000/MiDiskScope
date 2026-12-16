//! `apps`: las aplicaciones instaladas, de mayor a menor. Nunca desinstala.

use clap::Args;
use midiskscope_apps::{App, Inventory as _, SystemInventory, Uninstall};
use midiskscope_core::CancelToken;
use serde_json::{json, Value};

use crate::output::{self, size, Table};
use crate::text::t;
use crate::Common;

#[derive(Args, Debug)]
pub struct AppsArgs {
    /// How many applications to show (0: all).
    #[arg(long, default_value_t = 20)]
    pub top: usize,
    #[command(flatten)]
    pub common: Common,
}

pub fn run(args: &AppsArgs) -> crate::Result {
    output::progress(&t("apps-reading"));
    let apps = SystemInventory.load(&CancelToken::new());
    output::progress_done();
    let apps = largest(apps, args.top);
    if args.common.json {
        println!("{:#}", Value::Array(apps.iter().map(app_json).collect()));
    } else {
        print!("{}", table(&apps));
    }
    Ok(())
}

/// De mayor a menor; las de tamaño desconocido, al final. `top` 0 deja todas.
pub fn largest(mut apps: Vec<App>, top: usize) -> Vec<App> {
    apps.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.name.cmp(&b.name)));
    if top > 0 {
        apps.truncate(top);
    }
    apps
}

/// El comando sugerido para copiar, o el desinstalador del sistema.
fn uninstall(app: &App) -> &str {
    match &app.uninstall {
        Uninstall::Command(command) | Uninstall::Program(command) => command,
        Uninstall::Unknown => "",
    }
}

pub fn table(apps: &[App]) -> String {
    if apps.is_empty() {
        return format!("{}\n", t("apps-none"));
    }
    let mut table = Table::new(&[
        ("col-size", true),
        ("col-name", false),
        ("col-version", false),
        ("col-source", false),
        ("col-uninstall", false),
    ]);
    for app in apps {
        table.row(vec![
            app.size.map_or_else(|| "—".into(), size),
            app.name.clone(),
            app.version.clone(),
            app.source.name().into(),
            uninstall(app).into(),
        ]);
    }
    table.render()
}

fn app_json(app: &App) -> Value {
    json!({
        "name": app.name,
        "version": app.version,
        "publisher": app.publisher,
        "size": app.size,
        "source": app.source.name(),
        "installed": app.installed,
        "package": app.package,
        "uninstall": match &app.uninstall {
            Uninstall::Command(command) => json!({ "command": command }),
            Uninstall::Program(program) => json!({ "program": program }),
            Uninstall::Unknown => Value::Null,
        },
    })
}

#[cfg(test)]
mod tests {
    use midiskscope_apps::Source;

    use super::*;

    fn app(name: &str, size: Option<u64>) -> App {
        App {
            name: name.into(),
            version: "1.0".into(),
            publisher: None,
            size,
            source: Source::Apt,
            installed: None,
            package: name.into(),
            uninstall: Uninstall::Command(format!("sudo apt remove {name}")),
        }
    }

    #[test]
    fn largest_first_and_unknown_sizes_last() {
        let apps = vec![app("b", None), app("a", Some(10)), app("c", Some(30))];
        let names = |apps: Vec<App>| apps.into_iter().map(|a| a.name).collect::<Vec<_>>();
        assert_eq!(names(largest(apps.clone(), 0)), ["c", "a", "b"]);
        assert_eq!(names(largest(apps, 2)), ["c", "a"]);
    }

    #[test]
    fn the_table_shows_the_command_to_copy() {
        let text = table(&[app("gimp", Some(2048)), app("vim", None)]);
        assert!(text.contains("sudo apt remove gimp"), "{text}");
        assert!(
            text.lines().nth(2).unwrap().trim_start().starts_with('—'),
            "{text}"
        );
        assert_eq!(table(&[]), "No applications found.\n");
        let json = app_json(&app("gimp", None));
        assert_eq!(json["uninstall"]["command"], "sudo apt remove gimp");
        assert_eq!(json["size"], Value::Null);
    }
}
