//! Lectura de las salidas de npm y pnpm.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

/// Un paquete global antes de medirlo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub name: String,
    pub version: String,
    pub path: PathBuf,
}

/// `10.9.2` de `10.9.2\n` o `v22.12.0`. `None` si no parece una versión.
pub fn parse_version(output: &str) -> Option<String> {
    let line = output
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())?;
    let version = line.strip_prefix('v').unwrap_or(line);
    version
        .starts_with(|c: char| c.is_ascii_digit())
        .then(|| version.to_owned())
}

#[derive(Deserialize)]
struct NpmList {
    #[serde(default)]
    dependencies: BTreeMap<String, NpmPackage>,
}

#[derive(Deserialize)]
struct NpmPackage {
    #[serde(default)]
    version: Option<String>,
}

/// Paquetes de `npm ls -g --depth=0 --json`; `root` es la salida de `npm root -g`.
pub fn parse_npm_globals(json: &str, root: &Path) -> Result<Vec<Listed>, String> {
    let list: NpmList = serde_json::from_str(json).map_err(|e| e.to_string())?;
    Ok(list
        .dependencies
        .into_iter()
        .map(|(name, package)| Listed {
            path: root.join(&name),
            version: package.version.unwrap_or_default(),
            name,
        })
        .collect())
}

#[derive(Deserialize)]
struct PnpmList {
    #[serde(default)]
    dependencies: BTreeMap<String, PnpmPackage>,
}

#[derive(Deserialize)]
struct PnpmPackage {
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    path: Option<PathBuf>,
}

/// Paquetes de `pnpm ls -g --json`: una lista con un elemento por carpeta global.
pub fn parse_pnpm_globals(json: &str) -> Result<Vec<Listed>, String> {
    let lists: Vec<PnpmList> = serde_json::from_str(json).map_err(|e| e.to_string())?;
    Ok(lists
        .into_iter()
        .flat_map(|list| list.dependencies)
        .filter_map(|(name, package)| {
            Some(Listed {
                path: package.path?,
                version: package.version.unwrap_or_default(),
                name,
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name);
        std::fs::read_to_string(path).unwrap()
    }

    #[test]
    fn versions_lose_the_v_and_the_newline() {
        assert_eq!(parse_version("10.9.2\n").as_deref(), Some("10.9.2"));
        assert_eq!(parse_version("v22.12.0").as_deref(), Some("22.12.0"));
        assert_eq!(parse_version("\n  9.15.0  \n").as_deref(), Some("9.15.0"));
        assert_eq!(parse_version("command not found"), None);
        assert_eq!(parse_version(""), None);
    }

    #[test]
    fn npm_globals_are_read_with_their_folder() {
        let root = Path::new("/usr/lib/node_modules");
        let globals = parse_npm_globals(&fixture("npm-ls-global.json"), root).unwrap();
        let names: Vec<_> = globals.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["@angular/cli", "corepack", "npm", "typescript"]);
        assert_eq!(globals[3].version, "5.7.2");
        assert_eq!(globals[0].path, root.join("@angular/cli"));
    }

    #[test]
    fn npm_without_globals_is_empty() {
        let globals = parse_npm_globals("{}", Path::new("/x")).unwrap();
        assert!(globals.is_empty());
    }

    #[test]
    fn pnpm_globals_keep_the_path_pnpm_gives() {
        let globals = parse_pnpm_globals(&fixture("pnpm-ls-global.json")).unwrap();
        assert_eq!(globals.len(), 2);
        assert_eq!(globals[0].name, "eslint");
        assert_eq!(globals[0].version, "9.17.0");
        assert!(globals[0].path.ends_with("node_modules/eslint"));
    }

    #[test]
    fn pnpm_without_globals_is_empty() {
        assert!(parse_pnpm_globals("[]").unwrap().is_empty());
        assert!(parse_pnpm_globals(r#"[{"path": "/g"}]"#)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn broken_json_is_an_error() {
        assert!(parse_npm_globals("npm ERR!", Path::new("/x")).is_err());
        assert!(parse_pnpm_globals("{").is_err());
    }
}
