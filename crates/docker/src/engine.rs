//! Conexión con el daemon mediante bollard, con un runtime de tokio propio por llamada.

use std::future::Future;
use std::process::Command;
use std::time::Duration;

use bollard::context::resolve_host;
use bollard::query_parameters::{
    DataUsageOptionsBuilder, InspectImageOptions, ListContainersOptionsBuilder,
    ListImagesOptionsBuilder, PruneBuildOptionsBuilder, RemoveContainerOptionsBuilder,
    RemoveImageOptionsBuilder, RemoveVolumeOptionsBuilder,
};
use bollard::Docker;

use crate::availability::{classify, is_installed};
use crate::model::{Availability, Daemon, Snapshot};
use crate::parse::{self, DiskUsage};
use crate::plan::Target;

/// Por qué no se pudo leer Docker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadError {
    Unavailable(Availability),
    Failed(String),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unavailable(availability) => write!(f, "Docker: {availability:?}"),
            Self::Failed(message) => f.write_str(message),
        }
    }
}

/// Acceso a Docker. La aplicación usa [`DockerEngine`]; los tests, uno falso.
pub trait Engine: Send + Sync {
    /// Comprueba si se puede hablar con el daemon. Rápido.
    fn availability(&self) -> Availability;
    /// Lee todo lo que ocupa Docker. Puede tardar.
    fn snapshot(&self) -> Result<Snapshot, LoadError>;
    /// Borra un elemento sin forzar. Devuelve lo liberado si Docker lo informa.
    fn remove(&self, target: &Target) -> Result<Option<u64>, String>;
}

/// Dirección por defecto, la misma que usa la CLI (bollard no la exporta).
const DEFAULT_DOCKER_HOST: &str = if cfg!(windows) {
    "npipe:////./pipe/docker_engine"
} else {
    "unix:///var/run/docker.sock"
};

/// Lo que tarda como mucho en responder un daemon que está en marcha.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, Default)]
pub struct DockerEngine;

impl DockerEngine {
    fn block_on<T>(future: impl Future<Output = T>) -> Result<T, String> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|error| error.to_string())?;
        Ok(runtime.block_on(future))
    }

    /// Conecta como la CLI (`DOCKER_HOST`, contexto o socket por defecto) y acuerda la versión.
    /// Devuelve también la dirección, para mostrarla.
    async fn connect() -> Result<(Docker, String), LoadError> {
        let unavailable = |error: bollard::errors::Error| match classify(&error, is_installed()) {
            Some(availability) => LoadError::Unavailable(availability),
            None => LoadError::Failed(error.to_string()),
        };
        let host = resolve_host(DEFAULT_DOCKER_HOST).map_err(unavailable)?;
        let docker = Docker::connect_with_host(&host).map_err(unavailable)?;
        match tokio::time::timeout(CONNECT_TIMEOUT, docker.negotiate_version()).await {
            Ok(result) => result.map(|docker| (docker, host)).map_err(unavailable),
            Err(_) => Err(LoadError::Unavailable(Availability::DaemonStopped)),
        }
    }

    async fn load(docker: &Docker, host: &str) -> Result<Snapshot, bollard::errors::Error> {
        // La versión solo se muestra: si falla, no impide leer el resto.
        let version = docker.version().await.ok().and_then(|v| v.version);
        let images = ListImagesOptionsBuilder::new().shared_size(true).build();
        let containers = ListContainersOptionsBuilder::new()
            .all(true)
            .size(true)
            .build();
        let images = docker.list_images(Some(images)).await?;
        let containers = docker.list_containers(Some(containers)).await?;
        let usage = DataUsageOptionsBuilder::new().verbose(true).build();
        let usage = docker.df(Some(usage)).await?;

        let mut snapshot = Snapshot {
            images: images.into_iter().map(parse::image).collect(),
            containers: containers.into_iter().map(parse::container).collect(),
            daemon: Daemon::new(version, host),
            ..Snapshot::default()
        };
        snapshot.link_containers();
        let usage = parse::disk_usage(usage).or_else(cli_disk_usage);
        match usage {
            Some(DiskUsage {
                totals,
                volumes,
                build_cache,
            }) => {
                snapshot.totals = totals;
                snapshot.volumes = volumes;
                snapshot.build_cache = build_cache;
            }
            None => snapshot.totals = snapshot.estimate_totals(),
        }
        Ok(snapshot)
    }

    async fn remove_image(docker: &Docker, id: &str, tags: &[String]) -> Result<(), String> {
        let options = || RemoveImageOptionsBuilder::new().force(false).build();
        if tags.is_empty() {
            docker
                .remove_image(id, Some(options()), None)
                .await
                .map_err(message)?;
            return Ok(());
        }
        for tag in tags {
            // La etiqueta puede apuntar ya a otra imagen (un `pull` posterior).
            let current = docker.inspect_image(tag, None::<InspectImageOptions>).await;
            if current.ok().and_then(|image| image.id).as_deref() != Some(id) {
                continue;
            }
            docker
                .remove_image(tag, Some(options()), None)
                .await
                .map_err(message)?;
        }
        Ok(())
    }

    async fn remove_target(docker: &Docker, target: &Target) -> Result<Option<u64>, String> {
        match target {
            Target::Image { id, tags } => Self::remove_image(docker, id, tags).await?,
            Target::Container { id, .. } => {
                let options = RemoveContainerOptionsBuilder::new()
                    .force(false)
                    .v(false)
                    .build();
                docker
                    .remove_container(id, Some(options))
                    .await
                    .map_err(message)?;
            }
            Target::Volume { name } => {
                let options = RemoveVolumeOptionsBuilder::new().force(false).build();
                docker
                    .remove_volume(name, Some(options))
                    .await
                    .map_err(message)?;
            }
            Target::BuildCache => {
                let options = PruneBuildOptionsBuilder::new().all(true).build();
                let response = docker.prune_build(Some(options)).await.map_err(message)?;
                return Ok(response.space_reclaimed.and_then(|n| u64::try_from(n).ok()));
            }
        }
        Ok(None)
    }
}

impl Engine for DockerEngine {
    fn availability(&self) -> Availability {
        let result = Self::block_on(Self::connect());
        match result {
            Ok(Ok(_)) => Availability::Available,
            Ok(Err(LoadError::Unavailable(availability))) => availability,
            // Responde, aunque con un error: está en marcha.
            Ok(Err(LoadError::Failed(_))) | Err(_) => Availability::Available,
        }
    }

    fn snapshot(&self) -> Result<Snapshot, LoadError> {
        Self::block_on(async {
            let (docker, host) = Self::connect().await?;
            Self::load(&docker, &host)
                .await
                .map_err(|error| match classify(&error, true) {
                    Some(availability) => LoadError::Unavailable(availability),
                    None => LoadError::Failed(error.to_string()),
                })
        })
        .map_err(LoadError::Failed)?
    }

    fn remove(&self, target: &Target) -> Result<Option<u64>, String> {
        Self::block_on(async {
            let (docker, _) = Self::connect().await.map_err(|error| error.to_string())?;
            Self::remove_target(&docker, target).await
        })?
    }
}

/// Los daemons con la API anterior a la 1.52 usan otro formato en `/system/df`: se lee con
/// la CLI, que entiende ambos.
fn cli_disk_usage() -> Option<DiskUsage> {
    let run = |args: &[&str]| {
        let output = Command::new("docker").args(args).output().ok()?;
        output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
    };
    let totals = parse::cli_totals(&run(&["system", "df", "--format", "json"])?);
    let verbose = run(&["system", "df", "-v", "--format", "json"]).unwrap_or_default();
    let (volumes, build_cache) = parse::cli_verbose(&verbose);
    Some(DiskUsage {
        totals,
        volumes,
        build_cache,
    })
}

/// Las respuestas de error del daemon llevan un mensaje útil; el resto, su descripción.
fn message(error: bollard::errors::Error) -> String {
    match error {
        bollard::errors::Error::DockerResponseServerError { message, .. } => message,
        error => error.to_string(),
    }
}
