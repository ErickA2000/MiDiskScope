//! Lo que la CLI toma de los ajustes de la app: dónde están Docker, npm y pnpm (MEJORAS C10).
//! Lo demás (ocultos, exclusiones…) son opciones de cada orden.

use std::path::PathBuf;

use midiskscope_docker::DockerEngine;
use midiskscope_node::Programs;
use serde::Deserialize;

/// Rutas de las herramientas guardadas por la app; vacías si no hay ajustes.
#[derive(Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ToolPaths {
    pub docker_host: Option<String>,
    pub npm_path: Option<PathBuf>,
    pub pnpm_path: Option<PathBuf>,
}

impl ToolPaths {
    /// Las del `settings.json` de la app. Los tests nunca leen el del equipo.
    pub fn load() -> Self {
        if cfg!(test) {
            return Self::default();
        }
        crate::text::settings_file()
            .and_then(|file| std::fs::read_to_string(file).ok())
            .map(|text| Self::from_json(&text))
            .unwrap_or_default()
    }

    /// Un archivo que no se entiende cuenta como vacío.
    pub fn from_json(text: &str) -> Self {
        serde_json::from_str(text).unwrap_or_default()
    }

    pub fn programs(&self) -> Programs {
        Programs {
            npm: self.npm_path.clone(),
            pnpm: self.pnpm_path.clone(),
        }
    }

    pub fn docker(&self) -> DockerEngine {
        DockerEngine::new(self.docker_host.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_the_tool_paths_from_the_app_settings() {
        let paths = ToolPaths::from_json(
            r#"{"language":"es","docker_host":"/tmp/d.sock","npm_path":"/opt/npm","show_hidden":false}"#,
        );
        assert_eq!(paths.docker().host(), Some("unix:///tmp/d.sock"));
        assert_eq!(paths.programs().npm, Some(PathBuf::from("/opt/npm")));
        assert_eq!(paths.programs().pnpm, None);
    }

    #[test]
    fn unreadable_settings_leave_the_defaults() {
        assert_eq!(ToolPaths::from_json("{ roto"), ToolPaths::default());
        assert_eq!(ToolPaths::from_json("{}").docker().host(), None);
    }
}
