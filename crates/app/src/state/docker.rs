//! Docker: disponibilidad, lectura de lo que ocupa, selección y borrado.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{DateTime, Local};
use gpui_kit::{AppContext as _, Context};
use midiskscope_core::CancelToken;
use midiskscope_docker::{
    execute, Availability, DockerEngine, DockerPlan, Engine, LoadError, Removal, Snapshot, Target,
};

use super::{AppState, StateEvent};

/// Cada cuánto se actualiza el progreso del borrado (DISENO.md §10).
const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);

pub struct DockerRemoving {
    pub done: usize,
    pub total: usize,
    cancel: CancelToken,
}

impl DockerRemoving {
    pub fn cancel(&self) {
        self.cancel.cancel();
    }
}

pub struct DockerState {
    engine: Arc<dyn Engine>,
    /// `None` hasta que se comprueba por primera vez.
    pub availability: Option<Availability>,
    /// La última lectura correcta.
    pub snapshot: Option<Arc<Snapshot>>,
    pub loaded_at: Option<DateTime<Local>>,
    /// Error de la última lectura, si el daemon respondió pero algo falló.
    pub error: Option<String>,
    pub loading: Option<CancelToken>,
    pub removing: Option<DockerRemoving>,
    selected: HashSet<Target>,
}

/// Motor para los tests: nunca hay Docker.
struct Missing;

impl Engine for Missing {
    fn availability(&self) -> Availability {
        Availability::NotInstalled
    }

    fn snapshot(&self) -> Result<Snapshot, LoadError> {
        Err(LoadError::Unavailable(Availability::NotInstalled))
    }

    fn remove(&self, _: &Target) -> Result<Option<u64>, String> {
        Err("Docker no está instalado".into())
    }
}

impl Default for DockerState {
    fn default() -> Self {
        // Los tests no deben leer ni borrar nada del Docker del equipo.
        let engine: Arc<dyn Engine> = if cfg!(test) {
            Arc::new(Missing)
        } else {
            Arc::new(DockerEngine)
        };
        Self::with_engine(engine)
    }
}

impl DockerState {
    pub fn with_engine(engine: Arc<dyn Engine>) -> Self {
        Self {
            engine,
            availability: None,
            snapshot: None,
            loaded_at: None,
            error: None,
            loading: None,
            removing: None,
            selected: HashSet::new(),
        }
    }

    pub fn is_available(&self) -> bool {
        self.availability == Some(Availability::Available)
    }

    /// Lo que se puede borrar de un elemento: `None` si está en uso.
    fn removal(&self, target: &Target) -> Option<Removal> {
        let snapshot = self.snapshot.as_ref()?;
        match target {
            Target::Image { id, .. } => snapshot
                .images
                .iter()
                .find(|image| &image.id == id)
                .and_then(Removal::image),
            Target::Container { id, .. } => snapshot
                .containers
                .iter()
                .find(|container| &container.id == id)
                .and_then(Removal::container),
            Target::Volume { name } => snapshot
                .volumes
                .iter()
                .find(|volume| &volume.name == name)
                .and_then(Removal::volume),
            Target::BuildCache => None,
        }
    }

    pub fn is_selected(&self, target: &Target) -> bool {
        self.selected.contains(target)
    }

    /// Lo marcado que aún se puede borrar.
    pub fn selected(&self) -> DockerPlan {
        let removals = self.selected.iter().filter_map(|t| self.removal(t));
        DockerPlan::new(removals.collect())
    }

    fn set_snapshot(&mut self, snapshot: Snapshot) {
        self.snapshot = Some(Arc::new(snapshot));
        self.loaded_at = Some(Local::now());
        self.error = None;
        let selected = std::mem::take(&mut self.selected);
        self.selected = selected
            .into_iter()
            .filter_map(|target| Some(self.removal(&target)?.target))
            .collect();
    }
}

impl AppState {
    /// Comprueba en segundo plano si hay Docker, para la barra lateral (DISENO.md §6.2).
    pub fn detect_docker(&mut self, cx: &mut Context<Self>) {
        let engine = self.docker.engine.clone();
        let work = cx.background_spawn(async move { engine.availability() });
        cx.spawn(async move |this, cx| {
            let availability = work.await;
            let _ = this.update(cx, |this, cx| {
                // Una lectura completa ya terminada sabe más.
                if this.docker.loading.is_none() && this.docker.loaded_at.is_none() {
                    this.docker.availability = Some(availability);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Lee lo que ocupa Docker. No borra nada.
    pub fn load_docker(&mut self, cx: &mut Context<Self>) {
        if self.docker.loading.is_some() || self.docker.removing.is_some() {
            return;
        }
        let cancel = CancelToken::new();
        self.docker.loading = Some(cancel.clone());
        cx.notify();

        let engine = self.docker.engine.clone();
        let work = cx.background_spawn(async move { engine.snapshot() });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                this.docker.loading = None;
                if cancel.is_cancelled() {
                    cx.notify();
                    return;
                }
                let docker = &mut this.docker;
                match result {
                    Ok(snapshot) => {
                        docker.availability = Some(Availability::Available);
                        docker.set_snapshot(snapshot);
                    }
                    Err(LoadError::Unavailable(availability)) => {
                        docker.availability = Some(availability);
                        docker.snapshot = None;
                        docker.selected.clear();
                    }
                    Err(LoadError::Failed(message)) => {
                        docker.availability = Some(Availability::Available);
                        docker.error = Some(message);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn set_docker_selected(&mut self, target: Target, selected: bool, cx: &mut Context<Self>) {
        if !selected {
            self.docker.selected.remove(&target);
        } else if self.docker.removal(&target).is_some() {
            self.docker.selected.insert(target);
        }
        cx.notify();
    }

    /// Marca o desmarca de una vez los elementos dados que se puedan borrar.
    pub fn set_all_docker_selected(
        &mut self,
        targets: Vec<Target>,
        selected: bool,
        cx: &mut Context<Self>,
    ) {
        for target in targets {
            if !selected {
                self.docker.selected.remove(&target);
            } else if self.docker.removal(&target).is_some() {
                self.docker.selected.insert(target);
            }
        }
        cx.notify();
    }

    pub fn can_remove_docker(&self) -> bool {
        self.docker.loading.is_none() && self.docker.removing.is_none()
    }

    /// Ejecuta un plan ya confirmado por el usuario.
    pub fn remove_docker(&mut self, plan: DockerPlan, cx: &mut Context<Self>) {
        if !self.can_remove_docker() || plan.is_empty() {
            return;
        }
        let cancel = CancelToken::new();
        self.docker.removing = Some(DockerRemoving {
            done: 0,
            total: plan.removals.len(),
            cancel: cancel.clone(),
        });
        cx.notify();

        let engine = self.docker.engine.clone();
        let (events, received) = flume::unbounded();
        let work = cx.background_spawn(async move {
            let mut last = None::<Instant>;
            let mut progress = |done| {
                if last.is_none_or(|last| last.elapsed() >= PROGRESS_INTERVAL) {
                    last = Some(Instant::now());
                    let _ = events.send(done);
                }
            };
            execute(engine.as_ref(), plan, &cancel, &mut progress)
        });
        cx.spawn(async move |this, cx| {
            while let Ok(done) = received.recv_async().await {
                let _ = this.update(cx, |this, cx| {
                    if let Some(removing) = &mut this.docker.removing {
                        removing.done = done;
                        cx.notify();
                    }
                });
            }
            let report = work.await;
            let _ = this.update(cx, |this, cx| {
                this.docker.removing = None;
                this.freed += report.freed;
                for removal in &report.removed {
                    this.docker.selected.remove(&removal.target);
                }
                this.refresh_drives(cx);
                cx.emit(StateEvent::DockerRemoved(report));
                this.load_docker(cx);
            });
        })
        .detach();
    }
}

#[cfg(test)]
pub(crate) mod fake;

#[cfg(test)]
mod tests;
