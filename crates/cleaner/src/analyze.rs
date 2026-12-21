//! Qué limpiaría cada regla. Solo lee el disco.

use std::ffi::OsStr;
use std::fs::{self, DirEntry, Metadata};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use midiskscope_core::CancelToken;

use crate::in_use::Processes;
use crate::rules::{Kind, Places, Rule, Select, Target};

/// Lo que se borra de una vez: un archivo, o una carpeta con todo su contenido.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unit {
    pub path: PathBuf,
    pub size: u64,
    pub files: u64,
    /// Debe llevar al menos este tiempo sin cambios, también al borrarla.
    pub(crate) min_age: Duration,
    /// En la papelera, el archivo con los datos para restaurarla, que se borra con ella.
    pub(crate) trash_info: Option<PathBuf>,
}

/// Lo encontrado en una de las carpetas de la regla.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleGroup {
    pub path: PathBuf,
    pub size: u64,
    pub files: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleAnalysis {
    pub rule: Rule,
    pub groups: Vec<RuleGroup>,
    pub units: Vec<Unit>,
    /// Aplicación abierta que impide aplicar la regla.
    pub open_app: Option<String>,
    /// Alguna carpeta no se puede leer sin permisos: el tamaño real se desconoce.
    pub is_unknown: bool,
}

impl RuleAnalysis {
    pub fn size(&self) -> u64 {
        self.groups.iter().map(|group| group.size).sum()
    }

    pub fn files(&self) -> u64 {
        self.groups.iter().map(|group| group.files).sum()
    }

    /// Hay algo que limpiar y nada lo impide.
    pub fn is_selectable(&self) -> bool {
        self.open_app.is_none() && (!self.units.is_empty() || self.is_unknown)
    }
}

/// Analiza las reglas que tienen sentido en este equipo; las demás no aparecen.
pub fn analyze(
    rules: &[Rule],
    places: &Places,
    now: SystemTime,
    cancel: &CancelToken,
) -> Vec<RuleAnalysis> {
    let processes = Processes::now();
    rules
        .iter()
        .filter_map(|rule| analyze_rule(rule, places, &processes, now, cancel))
        .collect()
}

fn analyze_rule(
    rule: &Rule,
    places: &Places,
    processes: &Processes,
    now: SystemTime,
    cancel: &CancelToken,
) -> Option<RuleAnalysis> {
    let app = rule.app.as_ref().filter(|app| processes.is_running(app));
    let mut analysis = RuleAnalysis {
        rule: rule.clone(),
        groups: Vec::new(),
        units: Vec::new(),
        open_app: app.map(|app| app.name.clone()),
        is_unknown: false,
    };
    if cfg!(windows) && rule.kind == Kind::Trash {
        analysis.add_group(PathBuf::from("$Recycle.Bin"), recycle_bin(cancel));
        return Some(analysis);
    }
    // Con permisos de administrador da igual de quién sean los archivos.
    let owner = if rule.admin.is_none() {
        places.owner()
    } else {
        None
    };
    for target in &rule.targets {
        for path in places.resolve(&target.path) {
            let finder = Finder {
                target,
                owner,
                now,
                cancel,
            };
            match finder.find(&path) {
                Ok(mut units) => {
                    if rule.kind == Kind::Trash {
                        units.iter_mut().for_each(add_trash_info);
                    }
                    analysis.add_group(path, units);
                }
                Err(_) => {
                    analysis.is_unknown = true;
                    analysis.add_group(path, Vec::new());
                }
            }
        }
    }
    let found = !analysis.groups.is_empty() || rule.kind == Kind::Trash;
    found.then_some(analysis)
}

impl RuleAnalysis {
    fn add_group(&mut self, path: PathBuf, units: Vec<Unit>) {
        self.groups.push(RuleGroup {
            path,
            size: units.iter().map(|unit| unit.size).sum(),
            files: units.iter().map(|unit| unit.files).sum(),
        });
        self.units.extend(units);
    }
}

impl Places {
    /// Usuario dueño del home. En Windows no se comprueba.
    fn owner(&self) -> Option<u32> {
        let home = fs::metadata(self.resolve("{home}").first()?).ok()?;
        owner_of(&home)
    }
}

#[cfg(unix)]
fn owner_of(metadata: &Metadata) -> Option<u32> {
    Some(std::os::unix::fs::MetadataExt::uid(metadata))
}

#[cfg(not(unix))]
fn owner_of(_: &Metadata) -> Option<u32> {
    None
}

struct Finder<'a> {
    target: &'a Target,
    /// Solo lo que pertenezca a este usuario.
    owner: Option<u32>,
    now: SystemTime,
    cancel: &'a CancelToken,
}

impl Finder<'_> {
    fn find(&self, dir: &Path) -> io::Result<Vec<Unit>> {
        let mut units = Vec::new();
        for entry in fs::read_dir(dir)?.flatten() {
            if self.cancel.is_cancelled() {
                break;
            }
            let excluded = |name: &String| OsStr::new(name) == entry.file_name();
            if !self.target.exclude.iter().any(excluded) {
                self.visit(&entry, &mut units);
            }
        }
        Ok(units)
    }

    fn visit(&self, entry: &DirEntry, units: &mut Vec<Unit>) {
        let (path, Ok(metadata)) = (entry.path(), entry.metadata()) else {
            return;
        };
        if self.owner.is_some() && owner_of(&metadata) != self.owner {
            return;
        }
        if self.target.select == Select::Files {
            if metadata.is_dir() {
                // Una carpeta ilegible dentro de otra no impide limpiar el resto.
                units.extend(self.find(&path).unwrap_or_default());
                return;
            }
            if !metadata.is_file() || !self.has_extension(&entry.file_name()) {
                return;
            }
        }
        let Some(found) = measure(&path, self.cancel) else {
            return;
        };
        if found.is_older_than(self.target.min_age(), self.now) {
            units.push(Unit {
                path,
                size: found.size,
                files: found.files,
                min_age: self.target.min_age(),
                trash_info: None,
            });
        }
    }

    /// `app.log`, pero también `app.log.1` o `app.log.gz`.
    fn has_extension(&self, name: &OsStr) -> bool {
        let wanted = &self.target.extensions;
        let name = name.to_string_lossy();
        wanted.is_empty()
            || name
                .split('.')
                .skip(1)
                .any(|part| wanted.iter().any(|w| w == part))
    }
}

pub(crate) struct Measured {
    pub size: u64,
    files: u64,
    newest: SystemTime,
}

impl Measured {
    pub fn is_older_than(&self, age: Duration, now: SystemTime) -> bool {
        // Una fecha futura cuenta como reciente.
        age.is_zero()
            || now
                .duration_since(self.newest)
                .is_ok_and(|elapsed| elapsed >= age)
    }
}

/// Tamaño y último cambio de un archivo o carpeta. `None` si no se puede borrar con seguridad:
/// hay sockets u otros archivos especiales (algo lo está usando), carpetas ilegibles, o se canceló.
pub(crate) fn measure(path: &Path, cancel: &CancelToken) -> Option<Measured> {
    let metadata = fs::symlink_metadata(path).ok()?;
    let mut total = Measured {
        size: 0,
        files: 0,
        newest: last_change(&metadata),
    };
    if metadata.is_dir() {
        for entry in fs::read_dir(path).ok()? {
            if cancel.is_cancelled() {
                return None;
            }
            let child = measure(&entry.ok()?.path(), cancel)?;
            total.size += child.size;
            total.files += child.files;
            total.newest = total.newest.max(child.newest);
        }
    } else if metadata.is_file() || metadata.is_symlink() {
        total.size = metadata.len();
        total.files = 1;
    } else {
        return None;
    }
    Some(total)
}

/// Al extraer o copiar, un archivo recién creado puede conservar una fecha de modificación
/// antigua: cuenta también cuándo apareció.
fn last_change(metadata: &Metadata) -> SystemTime {
    let modified = metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH);
    #[cfg(unix)]
    let appeared = {
        let seconds = std::os::unix::fs::MetadataExt::ctime(metadata);
        SystemTime::UNIX_EPOCH + Duration::from_secs(seconds.max(0) as u64)
    };
    #[cfg(not(unix))]
    let appeared = metadata.created().unwrap_or(SystemTime::UNIX_EPOCH);
    modified.max(appeared)
}

/// `Trash/files/x` se describe en `Trash/info/x.trashinfo`.
fn add_trash_info(unit: &mut Unit) {
    let trash = unit.path.parent().and_then(Path::parent);
    if let (Some(trash), Some(name)) = (trash, unit.path.file_name()) {
        let mut name = name.to_owned();
        name.push(".trashinfo");
        unit.trash_info = Some(trash.join("info").join(name));
    }
}

#[cfg(windows)]
fn recycle_bin(cancel: &CancelToken) -> Vec<Unit> {
    let items = trash::os_limited::list().unwrap_or_default();
    let measured = items.into_iter().filter_map(|item| {
        // El identificador es la ruta real dentro de `$Recycle.Bin`.
        let path = PathBuf::from(&item.id);
        let found = measure(&path, cancel)?;
        Some(Unit {
            path,
            size: found.size,
            files: found.files,
            min_age: Duration::ZERO,
            trash_info: None,
        })
    });
    measured.collect()
}

#[cfg(not(windows))]
fn recycle_bin(_: &CancelToken) -> Vec<Unit> {
    Vec::new()
}
