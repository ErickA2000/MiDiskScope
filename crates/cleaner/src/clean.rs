//! Ejecución de las reglas de limpieza.

use std::borrow::Borrow;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use midiskscope_core::{CancelToken, ProtectedPaths};

use crate::admin::{AdminTask, Elevation};
use crate::analyze::{analyze, measure, RuleAnalysis, Unit};
use crate::delete::{remove_leaf, CleanItem, CleanPlan, DeleteMode};
use crate::in_use::{OpenFiles, Processes};
use crate::rules::{Kind, Places, Rule};

/// Por qué no se limpió algo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reason {
    InUse,
    PermissionDenied,
    Cancelled,
    /// Hay que cerrar antes esta aplicación.
    AppOpen(String),
    Protected,
    /// Falta el auxiliar que se ejecuta con permisos.
    NoHelper,
    Error(String),
}

impl Reason {
    /// Los demás motivos son saltos esperados.
    pub fn is_error(&self) -> bool {
        matches!(self, Self::NoHelper | Self::Error(_))
    }
}

/// Elementos de una regla que no se limpiaron por el mismo motivo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Incident {
    pub rule: String,
    pub reason: Reason,
    /// El elemento o, si son varios, la carpeta común. `None` si afecta a la regla entera.
    pub path: Option<PathBuf>,
    pub count: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CleanProgress {
    pub done: usize,
    pub total: usize,
    pub size: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CleanOutcome {
    /// Bytes borrados o, con [`DeleteMode::ToTrash`], movidos a la papelera.
    pub size: u64,
    /// Rutas que ya no existen.
    pub removed: Vec<PathBuf>,
    pub incidents: Vec<Incident>,
}

impl CleanOutcome {
    pub fn count(&self, errors: bool) -> usize {
        let incidents = self.incidents.iter();
        incidents
            .filter(|incident| incident.reason.is_error() == errors)
            .map(|incident| incident.count)
            .sum()
    }

    fn add(&mut self, rule: &Rule, reason: Reason, path: Option<&Path>) {
        let same = self.incidents.iter_mut().find(|i| {
            i.rule == rule.id && i.reason == reason && i.path.is_some() == path.is_some()
        });
        match (same, path) {
            (Some(incident), Some(path)) => {
                incident.count += 1;
                let mut common = incident.path.take().unwrap_or_default();
                while !path.starts_with(&common) || path == common {
                    if !common.pop() {
                        break;
                    }
                }
                incident.path = Some(common);
            }
            (Some(_), None) => {}
            (None, path) => self.incidents.push(Incident {
                rule: rule.id.clone(),
                reason,
                path: path.map(Path::to_owned),
                count: 1,
            }),
        }
    }
}

/// Lo que se borraría y lo que queda fuera por estar protegido. No toca el disco.
///
/// Las reglas que solo admiten borrado permanente se omiten con [`DeleteMode::ToTrash`].
pub fn preview_rules(
    rules: &[impl Borrow<RuleAnalysis>],
    mode: DeleteMode,
    protected: &ProtectedPaths,
) -> CleanPlan {
    let units = rules
        .iter()
        .map(Borrow::borrow)
        .filter(|analysis| allows(&analysis.rule, mode) && analysis.rule.admin.is_none())
        .flat_map(|analysis| &analysis.units);
    let items = units.map(|unit| CleanItem {
        path: unit.path.clone(),
        size: unit.size,
    });
    if cfg!(windows) {
        // Vaciar la papelera es la única limpieza que entra en un árbol protegido.
        let (bin, items): (Vec<_>, Vec<_>) = items.partition(|item| is_recycled(&item.path));
        let mut plan = crate::delete::preview(items, protected);
        plan.items.extend(bin);
        return plan;
    }
    crate::delete::preview(items.collect(), protected)
}

fn allows(rule: &Rule, mode: DeleteMode) -> bool {
    mode == DeleteMode::Permanent || !rule.is_permanent_only()
}

fn is_recycled(path: &Path) -> bool {
    path.components()
        .any(|c| c.as_os_str().eq_ignore_ascii_case("$Recycle.Bin"))
}

/// Ejecuta las reglas ya confirmadas por el usuario y sigue con el resto si algo falla.
///
/// Cada elemento se vuelve a comprobar justo antes de borrarlo: protegido, en uso o modificado.
/// `elevate` pide permisos una sola vez, para todas las reglas que los necesitan.
pub fn clean(
    rules: &[impl Borrow<RuleAnalysis>],
    mode: DeleteMode,
    places: &Places,
    protected: &ProtectedPaths,
    cancel: &CancelToken,
    elevate: &dyn Fn(&[AdminTask]) -> Elevation,
    progress: &mut dyn FnMut(CleanProgress),
) -> CleanOutcome {
    let rules: Vec<_> = rules
        .iter()
        .map(Borrow::borrow)
        .filter(|analysis| allows(&analysis.rule, mode))
        .collect();
    let (admin, user): (Vec<_>, Vec<_>) = rules.into_iter().partition(|a| a.rule.admin.is_some());
    let mut job = Job {
        mode,
        protected,
        cancel,
        open_files: OpenFiles::now(),
        now: SystemTime::now(),
        outcome: CleanOutcome::default(),
    };
    let mut state = CleanProgress {
        total: user.iter().map(|a| a.units.len()).sum::<usize>() + admin.len(),
        ..Default::default()
    };
    progress(state);

    let processes = Processes::now();
    for analysis in user {
        let rule = &analysis.rule;
        if let Some(app) = rule.app.as_ref().filter(|app| processes.is_running(app)) {
            job.outcome
                .add(rule, Reason::AppOpen(app.name.clone()), None);
            state.done += analysis.units.len();
            continue;
        }
        for unit in &analysis.units {
            if cancel.is_cancelled() {
                job.outcome.add(rule, Reason::Cancelled, None);
                break;
            }
            job.clean_unit(rule, unit);
            state.done += 1;
            state.size = job.outcome.size;
            progress(state);
        }
    }
    if !admin.is_empty() {
        job.clean_admin(&admin, places, elevate);
        state.done = state.total;
        state.size = job.outcome.size;
        progress(state);
    }
    job.outcome
}

struct Job<'a> {
    mode: DeleteMode,
    protected: &'a ProtectedPaths,
    cancel: &'a CancelToken,
    open_files: OpenFiles,
    now: SystemTime,
    outcome: CleanOutcome,
}

impl Job<'_> {
    fn clean_unit(&mut self, rule: &Rule, unit: &Unit) {
        let path = &unit.path;
        let in_recycle_bin = cfg!(windows) && rule.kind == Kind::Trash;
        if fs::symlink_metadata(path).is_err_and(|e| e.kind() == io::ErrorKind::NotFound) {
            return; // ya no está: nada que hacer
        }
        if !in_recycle_bin && self.protected.is_protected(path) {
            return self.skip(rule, Reason::Protected, path);
        }
        let Some(found) = measure(path, self.cancel) else {
            let reason = if self.cancel.is_cancelled() {
                Reason::Cancelled
            } else {
                Reason::InUse
            };
            return self.skip(rule, reason, path);
        };
        if self.open_files.contains(path) || !found.is_older_than(unit.min_age, self.now) {
            return self.skip(rule, Reason::InUse, path);
        }

        let before = self.outcome.size;
        match self.mode {
            _ if in_recycle_bin => match purge(path) {
                Ok(()) => self.outcome.size += found.size,
                Err(error) => self.skip(rule, Reason::Error(error), path),
            },
            DeleteMode::ToTrash => match trash::delete(path) {
                Ok(()) => self.outcome.size += found.size,
                Err(error) => self.skip(rule, Reason::Error(error.to_string()), path),
            },
            DeleteMode::Permanent => self.remove(rule, path),
        }
        let gone = fs::symlink_metadata(path).is_err();
        tracing::info!(
            rule = rule.id,
            path = %path.display(),
            size = self.outcome.size - before,
            mode = ?self.mode,
            complete = gone,
            "limpieza"
        );
        if gone {
            self.outcome.removed.push(path.clone());
            if let Some(info) = &unit.trash_info {
                let _ = fs::remove_file(info);
            }
        }
    }

    fn skip(&mut self, rule: &Rule, reason: Reason, path: &Path) {
        tracing::info!(rule = rule.id, path = %path.display(), ?reason, "no se limpió");
        self.outcome.add(rule, reason, Some(path));
    }

    /// Borra todo lo posible dentro de `path` sin seguir enlaces.
    fn remove(&mut self, rule: &Rule, path: &Path) {
        if self.cancel.is_cancelled() {
            return self.skip(rule, Reason::Cancelled, path);
        }
        let result = fs::symlink_metadata(path).and_then(|metadata| {
            if !metadata.is_dir() {
                remove_leaf(path)?;
                self.outcome.size += metadata.len();
                return Ok(());
            }
            let incidents = self.outcome.incidents.len();
            let counted = self.outcome.count(true) + self.outcome.count(false);
            for entry in fs::read_dir(path)? {
                self.remove(rule, &entry?.path());
            }
            let failed = self.outcome.incidents.len() != incidents
                || self.outcome.count(true) + self.outcome.count(false) != counted;
            match fs::remove_dir(path) {
                Err(_) if failed => Ok(()), // queda dentro algo ya anotado
                result => result,
            }
        });
        match result {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                self.skip(rule, Reason::from(error), path);
            }
            _ => {}
        }
    }

    fn clean_admin(
        &mut self,
        rules: &[&RuleAnalysis],
        places: &Places,
        elevate: &dyn Fn(&[AdminTask]) -> Elevation,
    ) {
        let whole = |job: &mut Self, reason: Reason| {
            for analysis in rules {
                job.outcome.add(&analysis.rule, reason.clone(), None);
            }
        };
        if self.cancel.is_cancelled() {
            return whole(self, Reason::Cancelled);
        }
        let tasks: Vec<_> = rules.iter().filter_map(|a| a.rule.admin).collect();
        let result = elevate(&tasks);
        tracing::info!(?tasks, ?result, "limpieza con permisos");
        match result {
            Elevation::Denied => whole(self, Reason::PermissionDenied),
            Elevation::NoHelper => whole(self, Reason::NoHelper),
            Elevation::Error(error) => whole(self, Reason::Error(error)),
            Elevation::Done { failed } => {
                let uncancelled = CancelToken::new();
                for analysis in rules {
                    let rule = &analysis.rule;
                    if rule.admin.is_some_and(|task| failed.contains(&task)) {
                        self.outcome.add(rule, Reason::Error(String::new()), None);
                    }
                    // El auxiliar no informa de tamaños: se mide lo que queda.
                    let left = analyze(std::slice::from_ref(rule), places, self.now, &uncancelled);
                    let left = left.iter().map(RuleAnalysis::size).sum();
                    self.outcome.size += analysis.size().saturating_sub(left);
                    let units = analysis.units.iter().map(|unit| &unit.path);
                    let gone = units.filter(|path| fs::symlink_metadata(path).is_err());
                    self.outcome.removed.extend(gone.cloned());
                }
            }
        }
    }
}

impl From<io::Error> for Reason {
    fn from(error: io::Error) -> Self {
        // Windows: violación de uso compartido y de bloqueo. Unix: EBUSY y ETXTBSY.
        let busy: &[i32] = if cfg!(windows) { &[32, 33] } else { &[16, 26] };
        if error
            .raw_os_error()
            .is_some_and(|code| busy.contains(&code))
        {
            Self::InUse
        } else if error.kind() == io::ErrorKind::PermissionDenied {
            Self::PermissionDenied
        } else {
            Self::Error(error.to_string())
        }
    }
}

#[cfg(windows)]
fn purge(path: &Path) -> Result<(), String> {
    let items = trash::os_limited::list().map_err(|error| error.to_string())?;
    let items: Vec<_> = items
        .into_iter()
        .filter(|item| Path::new(&item.id) == path)
        .collect();
    trash::os_limited::purge_all(items).map_err(|error| error.to_string())
}

#[cfg(not(windows))]
fn purge(_: &Path) -> Result<(), String> {
    unreachable!("solo Windows vacía la papelera a través del sistema")
}

#[cfg(all(test, target_os = "linux"))]
#[path = "clean_tests.rs"]
mod tests;
