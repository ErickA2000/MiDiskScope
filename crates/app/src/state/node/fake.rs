//! Node falso para los tests: nunca se recorre el disco ni se ejecuta npm o pnpm.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use midiskscope_core::CancelToken;
use midiskscope_node::{
    GlobalPackage, Manager, Project, SearchEvent, Store, Tool, ToolKind, Toolchain, Tools,
};

/// Devuelve `tools` y, al buscar, `projects` con la ruta cambiada a la carpeta pedida.
pub struct FakeToolchain {
    pub tools: Mutex<Tools>,
    pub projects: Vec<Project>,
    pub cleaned: Mutex<Vec<ToolKind>>,
    /// Carpetas en las que se ha buscado.
    pub searched: Mutex<Vec<PathBuf>>,
}

impl FakeToolchain {
    pub fn new(tools: Tools, projects: Vec<Project>) -> Self {
        Self {
            tools: Mutex::new(tools),
            projects,
            cleaned: Mutex::new(Vec::new()),
            searched: Mutex::new(Vec::new()),
        }
    }
}

impl Toolchain for FakeToolchain {
    fn is_installed(&self) -> bool {
        let tools = self.tools.lock().unwrap();
        tools.node.is_some() || tools.npm.is_some() || tools.pnpm.is_some()
    }

    fn inspect(&self, _: &CancelToken) -> Tools {
        self.tools.lock().unwrap().clone()
    }

    fn search(
        &self,
        root: &Path,
        cancel: &CancelToken,
        on_event: &mut dyn FnMut(SearchEvent),
    ) -> bool {
        self.searched.lock().unwrap().push(root.to_path_buf());
        on_event(SearchEvent::Visiting(root.to_path_buf()));
        for project in &self.projects {
            if cancel.is_cancelled() {
                return false;
            }
            let mut project = project.clone();
            project.path = root.join(project.path.file_name().unwrap());
            on_event(SearchEvent::Found(project));
        }
        true
    }

    fn clean_cache(&self, kind: ToolKind) -> Result<(), String> {
        let mut tools = self.tools.lock().unwrap();
        let tool = match kind {
            ToolKind::Npm => tools.npm.as_mut(),
            ToolKind::Pnpm => tools.pnpm.as_mut(),
        }
        .ok_or("no instalado")?;
        if let Some(cache) = &mut tool.cache {
            cache.size = 0;
        }
        self.cleaned.lock().unwrap().push(kind);
        Ok(())
    }
}

/// Un día en segundos.
pub const DAY: i64 = 86_400;

/// Las fechas de los proyectos van hacia atrás desde ahora: el filtro de la vista usa la hora
/// real.
pub fn now() -> i64 {
    chrono::Local::now().timestamp()
}

fn project(name: &str, size: u64, freeable: u64, manager: Manager, days: i64) -> Project {
    Project {
        name: name.into(),
        path: PathBuf::from("/fake").join(name),
        size,
        freeable,
        manager,
        last_activity: now() - days * DAY,
    }
}

/// mi-api (npm, 620, hace 120 días), landing (pnpm, 410 que liberan 38, hace 400 días),
/// nuevo (yarn, 50, hace 2 días).
pub fn projects() -> Vec<Project> {
    vec![
        project("mi-api", 620, 620, Manager::Npm, 120),
        project("landing", 410, 38, Manager::Pnpm, 400),
        project("nuevo", 50, 50, Manager::Yarn, 2),
    ]
}

fn global(name: &str, manager: ToolKind, size: u64) -> GlobalPackage {
    GlobalPackage {
        name: name.into(),
        version: "1.0.0".into(),
        manager,
        size,
    }
}

/// npm 10.9.2 (caché 1400, 2 globales) y pnpm 9.15.0 (store 3800, 1 global).
pub fn tools() -> Tools {
    Tools {
        node: Some("22.12.0".into()),
        npm: Some(Tool {
            kind: ToolKind::Npm,
            version: Some("10.9.2".into()),
            cache: Some(Store {
                path: PathBuf::from("/fake/.npm/_cacache"),
                size: 1400,
            }),
            globals: vec![
                global("typescript", ToolKind::Npm, 20),
                global("npm", ToolKind::Npm, 10),
            ],
        }),
        pnpm: Some(Tool {
            kind: ToolKind::Pnpm,
            version: Some("9.15.0".into()),
            cache: Some(Store {
                path: PathBuf::from("/fake/pnpm/store"),
                size: 3800,
            }),
            globals: vec![global("eslint", ToolKind::Pnpm, 30)],
        }),
    }
}
