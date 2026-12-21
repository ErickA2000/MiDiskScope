//! Conexión con el daemon mediante bollard, con un runtime de tokio propio por llamada.

use std::future::Future;
use std::path::{Path, PathBuf};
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
use crate::vdisk::{system_virtual_disks, VirtualDisk};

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
    /// Discos virtuales de Docker Desktop y WSL (solo Windows). Se leen aunque el daemon esté
    /// parado: es cuando se pueden compactar.
    fn virtual_disks(&self) -> Vec<VirtualDisk> {
        Vec::new()
    }
}

/// Dirección por defecto, la misma que usa la CLI (bollard no la exporta).
const DEFAULT_DOCKER_HOST: &str = if cfg!(windows) {
    "npipe:////./pipe/docker_engine"
} else {
    "unix:///var/run/docker.sock"
};

/// Sockets de Podman, el del usuario antes que el del sistema. Su API es compatible con la de
/// Docker.
pub fn podman_sockets() -> Vec<PathBuf> {
    if cfg!(windows) {
        return Vec::new();
    }
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
    runtime
        .map(|dir| dir.join("podman/podman.sock"))
        .into_iter()
        .chain([PathBuf::from("/run/podman/podman.sock")])
        .collect()
}

/// Si Docker no tiene socket en la dirección por defecto y Podman sí, la de Podman. Solo con
/// la dirección por defecto: la de `DOCKER_HOST`, un contexto o los ajustes se respeta.
fn podman_fallback(host: &str) -> Option<String> {
    let socket = host.strip_prefix("unix://")?;
    if host != DEFAULT_DOCKER_HOST || Path::new(socket).exists() {
        return None;
    }
    let podman = podman_sockets().into_iter().find(|path| path.exists())?;
    Some(format!("unix://{}", podman.display()))
}

/// Lo que tarda como mucho en responder un daemon que está en marcha.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

/// Docker del equipo.
#[derive(Clone, Debug, Default)]
pub struct DockerEngine {
    /// Dirección elegida por el usuario; `None`, la de la CLI.
    host: Option<String>,
}

impl DockerEngine {
    /// `host` es la dirección del daemon (`unix:///…`, `npipe:////./pipe/…`, `tcp://…` o la ruta
    /// del socket). `None` o vacía: la misma que la CLI (`DOCKER_HOST`, contexto activo o
    /// socket por defecto).
    pub fn new(host: Option<String>) -> Self {
        Self {
            host: host.as_deref().and_then(normalize_host),
        }
    }

    /// La dirección elegida, ya completada con su esquema.
    pub fn host(&self) -> Option<&str> {
        self.host.as_deref()
    }

    fn block_on<T>(future: impl Future<Output = T>) -> Result<T, String> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|error| error.to_string())?;
        Ok(runtime.block_on(future))
    }

    /// Conecta como la CLI (`DOCKER_HOST`, contexto o socket por defecto) y acuerda la versión.
    /// Devuelve también la dirección, para mostrarla.
    async fn connect(&self) -> Result<(Docker, String), LoadError> {
        let unavailable = |error: bollard::errors::Error| match classify(&error, is_installed()) {
            Some(availability) => LoadError::Unavailable(availability),
            None => LoadError::Failed(error.to_string()),
        };
        let host = match &self.host {
            Some(host) => host.clone(),
            None => {
                let host = resolve_host(DEFAULT_DOCKER_HOST).map_err(unavailable)?;
                podman_fallback(&host).unwrap_or(host)
            }
        };
        let docker = Docker::connect_with_host(&host).map_err(unavailable)?;
        match tokio::time::timeout(CONNECT_TIMEOUT, docker.negotiate_version()).await {
            Ok(result) => result.map(|docker| (docker, host)).map_err(unavailable),
            Err(_) => Err(LoadError::Unavailable(Availability::DaemonStopped)),
        }
    }

    async fn load(docker: &Docker, host: &str) -> Result<Snapshot, bollard::errors::Error> {
        // La versión solo se muestra: si falla, no impide leer el resto.
        let version = docker.version().await.ok();
        let podman = version.as_ref().is_some_and(|version| {
            let components = version.components.iter().flatten();
            components.into_iter().any(|c| c.name.contains("Podman"))
        });
        let version = version.and_then(|v| v.version);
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
        snapshot.daemon.podman |= podman;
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
        let result = Self::block_on(self.connect());
        match result {
            Ok(Ok(_)) => Availability::Available,
            Ok(Err(LoadError::Unavailable(availability))) => availability,
            // Responde, aunque con un error: está en marcha.
            Ok(Err(LoadError::Failed(_))) | Err(_) => Availability::Available,
        }
    }

    fn snapshot(&self) -> Result<Snapshot, LoadError> {
        Self::block_on(async {
            let (docker, host) = self.connect().await?;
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
            let (docker, _) = self.connect().await.map_err(|error| error.to_string())?;
            Self::remove_target(&docker, target).await
        })?
    }

    fn virtual_disks(&self) -> Vec<VirtualDisk> {
        system_virtual_disks()
    }
}

/// Completa la dirección que escribe el usuario: una ruta es un socket (`unix://`) o, en
/// Windows, una tubería con nombre (`npipe://`); `host:puerto` es `tcp://`. `None` si está vacía.
pub fn normalize_host(host: &str) -> Option<String> {
    let host = host.trim();
    if host.is_empty() {
        return None;
    }
    if host.contains("://") {
        return Some(host.to_owned());
    }
    let pipe = host.replace('\\', "/");
    if pipe.starts_with("//./pipe/") {
        return Some(format!("npipe://{pipe}"));
    }
    if host.starts_with('/') {
        return Some(format!("unix://{host}"));
    }
    Some(format!("tcp://{host}"))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completes_the_address_the_user_types() {
        assert_eq!(normalize_host("  "), None);
        assert_eq!(
            normalize_host("/run/user/1000/docker.sock").as_deref(),
            Some("unix:///run/user/1000/docker.sock")
        );
        assert_eq!(
            normalize_host(r"\\.\pipe\docker_engine").as_deref(),
            Some("npipe:////./pipe/docker_engine")
        );
        assert_eq!(
            normalize_host("localhost:2375").as_deref(),
            Some("tcp://localhost:2375")
        );
        assert_eq!(
            normalize_host(" tcp://10.0.0.2:2376 ").as_deref(),
            Some("tcp://10.0.0.2:2376")
        );
    }

    #[test]
    fn an_empty_address_uses_the_cli_one() {
        assert_eq!(DockerEngine::new(Some(String::new())).host(), None);
        assert_eq!(DockerEngine::new(None).host(), None);
        assert_eq!(
            DockerEngine::new(Some("/tmp/d.sock".into())).host(),
            Some("unix:///tmp/d.sock")
        );
    }
}
