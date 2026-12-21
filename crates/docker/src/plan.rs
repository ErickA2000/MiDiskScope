//! Qué borrar de Docker y cómo (PLANIFICACION.md §4.3 y §7).
//!
//! Nunca se fuerza un borrado: el propio daemon se niega a borrar contenedores en marcha y
//! imágenes o volúmenes en uso, aunque hayan cambiado desde que se calculó el plan.

use midiskscope_core::CancelToken;

use crate::engine::Engine;
use crate::model::{Container, Image, Snapshot, Volume};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    /// Se borra quitando cada etiqueta; sin etiquetas, por su ID.
    Image {
        id: String,
        tags: Vec<String>,
    },
    Container {
        id: String,
        name: String,
    },
    Volume {
        name: String,
    },
    /// Toda la caché de build que no esté en uso (`docker builder prune --all`).
    BuildCache,
}

impl Target {
    /// Orden de ejecución: un contenedor antes que su imagen y sus volúmenes.
    fn order(&self) -> u8 {
        match self {
            Self::Container { .. } => 0,
            Self::Image { .. } => 1,
            Self::Volume { .. } => 2,
            Self::BuildCache => 3,
        }
    }

    /// Texto para el registro.
    pub fn describe(&self) -> String {
        match self {
            Self::Image { id, tags } if tags.is_empty() => format!("imagen {id}"),
            Self::Image { tags, .. } => format!("imagen {}", tags.join(", ")),
            Self::Container { name, .. } => format!("contenedor {name}"),
            Self::Volume { name } => format!("volumen {name}"),
            Self::BuildCache => "caché de build".into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Removal {
    pub target: Target,
    /// Espacio que se espera liberar.
    pub size: u64,
}

impl Removal {
    /// `None` si la imagen está en uso.
    pub fn image(image: &Image) -> Option<Self> {
        (!image.is_in_use()).then(|| Self {
            target: Target::Image {
                id: image.id.clone(),
                tags: image.tags.clone(),
            },
            size: image.unique_size(),
        })
    }

    /// `None` si el contenedor está activo.
    pub fn container(container: &Container) -> Option<Self> {
        container.state.is_stopped().then(|| Self {
            target: Target::Container {
                id: container.id.clone(),
                name: container.name.clone(),
            },
            size: container.size,
        })
    }

    /// `None` si el volumen está en uso o no se sabe.
    pub fn volume(volume: &Volume) -> Option<Self> {
        (!volume.is_in_use()).then(|| Self {
            target: Target::Volume {
                name: volume.name.clone(),
            },
            size: volume.size.unwrap_or(0),
        })
    }
}

/// Limpiezas rápidas del menú (DISENO.md §4.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickClean {
    DanglingImages,
    UnusedImages,
    StoppedContainers,
    BuildCache,
    UnusedVolumes,
}

impl QuickClean {
    pub const ALL: [Self; 5] = [
        Self::DanglingImages,
        Self::UnusedImages,
        Self::StoppedContainers,
        Self::BuildCache,
        Self::UnusedVolumes,
    ];
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DockerPlan {
    pub removals: Vec<Removal>,
}

impl DockerPlan {
    pub fn new(mut removals: Vec<Removal>) -> Self {
        removals.sort_by_key(|removal| removal.target.order());
        removals.dedup_by(|a, b| a.target == b.target);
        Self { removals }
    }

    /// Lo mismo que haría `docker … prune`, pero solo con lo que se ve ahora.
    pub fn quick(snapshot: &Snapshot, clean: QuickClean) -> Self {
        let removals = match clean {
            QuickClean::DanglingImages => snapshot
                .images
                .iter()
                .filter(|image| image.is_dangling())
                .filter_map(Removal::image)
                .collect(),
            QuickClean::UnusedImages => snapshot.images.iter().filter_map(Removal::image).collect(),
            QuickClean::StoppedContainers => snapshot
                .containers
                .iter()
                .filter_map(Removal::container)
                .collect(),
            QuickClean::UnusedVolumes => snapshot
                .volumes
                .iter()
                .filter_map(Removal::volume)
                .collect(),
            QuickClean::BuildCache => {
                let size = snapshot.totals.build_cache.reclaimable;
                let any = snapshot.build_cache.iter().any(|entry| !entry.in_use);
                if size > 0 || any {
                    vec![Removal {
                        target: Target::BuildCache,
                        size,
                    }]
                } else {
                    Vec::new()
                }
            }
        };
        Self::new(removals)
    }

    pub fn total_size(&self) -> u64 {
        self.removals.iter().map(|removal| removal.size).sum()
    }

    /// Borrar volúmenes es de riesgo alto: pueden tener datos que no están en otro sitio.
    pub fn is_high_risk(&self) -> bool {
        self.removals
            .iter()
            .any(|removal| matches!(removal.target, Target::Volume { .. }))
    }

    pub fn is_empty(&self) -> bool {
        self.removals.is_empty()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DockerReport {
    pub removed: Vec<Removal>,
    pub failed: Vec<(Removal, String)>,
    /// Lo que no se llegó a intentar por cancelar.
    pub cancelled: Vec<Removal>,
    /// Espacio liberado: el que informa Docker o, si no, el estimado.
    pub freed: u64,
}

/// Ejecuta un plan ya confirmado. `progress` recibe cuántos se han procesado.
pub fn execute(
    engine: &dyn Engine,
    plan: DockerPlan,
    cancel: &CancelToken,
    progress: &mut dyn FnMut(usize),
) -> DockerReport {
    let mut report = DockerReport::default();
    for (index, removal) in plan.removals.into_iter().enumerate() {
        if cancel.is_cancelled() {
            report.cancelled.push(removal);
            continue;
        }
        let what = removal.target.describe();
        match engine.remove(&removal.target) {
            Ok(freed) => {
                let freed = freed.unwrap_or(removal.size);
                tracing::info!(%what, size = freed, mode = "docker", "borrado");
                report.freed += freed;
                report.removed.push(removal);
            }
            Err(error) => {
                tracing::warn!(%what, size = removal.size, mode = "docker", %error, "no se pudo borrar");
                report.failed.push((removal, error));
            }
        }
        progress(index + 1);
    }
    report
}

#[cfg(test)]
#[path = "plan_tests.rs"]
mod tests;
