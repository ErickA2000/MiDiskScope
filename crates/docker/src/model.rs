//! Datos de Docker tal como los muestra la aplicación (DISENO.md §2).

/// Si se puede hablar con Docker y, si no, por qué (PLANIFICACION.md §4.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Availability {
    NotInstalled,
    /// Instalado, pero el daemon no responde.
    DaemonStopped,
    /// El usuario no puede abrir el socket (fuera del grupo `docker`).
    PermissionDenied,
    Available,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub id: String,
    /// `repositorio:etiqueta`; vacío si la imagen es huérfana.
    pub tags: Vec<String>,
    pub size: u64,
    /// Parte compartida con otras imágenes. `None` si el daemon no la calcula.
    pub shared_size: Option<u64>,
    /// Segundos desde 1970.
    pub created: i64,
    /// Nombres de los contenedores que la usan, estén o no en marcha.
    pub used_by: Vec<String>,
}

impl Image {
    pub fn is_dangling(&self) -> bool {
        self.tags.is_empty()
    }

    pub fn is_in_use(&self) -> bool {
        !self.used_by.is_empty()
    }

    /// Lo que se libera al borrarla: lo que no comparte con otras imágenes.
    pub fn unique_size(&self) -> u64 {
        self.size.saturating_sub(self.shared_size.unwrap_or(0))
    }

    /// Identificador corto, como el de `docker images`.
    pub fn short_id(&self) -> &str {
        short_id(&self.id)
    }

    /// Nombre para mostrar: la primera etiqueta o `<none>:<none>`.
    pub fn name(&self) -> &str {
        self.tags.first().map_or("<none>:<none>", String::as_str)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContainerState {
    Running,
    Paused,
    Restarting,
    Created,
    Exited,
    Dead,
    Other,
}

impl ContainerState {
    pub fn parse(state: &str) -> Self {
        match state.to_ascii_lowercase().as_str() {
            "running" => Self::Running,
            "paused" => Self::Paused,
            "restarting" => Self::Restarting,
            "created" => Self::Created,
            "exited" | "stopped" => Self::Exited,
            "dead" => Self::Dead,
            _ => Self::Other,
        }
    }

    /// Lo que borra `docker container prune`: todo lo que no está activo.
    pub fn is_stopped(self) -> bool {
        matches!(self, Self::Created | Self::Exited | Self::Dead)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Container {
    pub id: String,
    pub name: String,
    /// Imagen tal como se pidió al crearlo (`node:22`).
    pub image: String,
    pub image_id: String,
    pub state: ContainerState,
    /// Texto del daemon, como «Exited (0) 3 days ago».
    pub status: String,
    /// Tamaño de la capa de escritura.
    pub size: u64,
    pub created: i64,
}

impl Container {
    pub fn short_id(&self) -> &str {
        short_id(&self.id)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Volume {
    pub name: String,
    pub driver: String,
    /// `None` si el daemon no lo sabe (volúmenes de drivers remotos).
    pub size: Option<u64>,
    /// Contenedores que lo montan. `None` si el daemon no lo sabe.
    pub links: Option<u64>,
    pub created: Option<i64>,
}

impl Volume {
    /// Si no se sabe, se considera en uso: nunca se ofrece borrarlo.
    pub fn is_in_use(&self) -> bool {
        self.links != Some(0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CacheEntry {
    pub id: String,
    pub kind: String,
    pub description: String,
    pub size: u64,
    pub in_use: bool,
    pub shared: bool,
    pub last_used: Option<i64>,
}

/// Una fila de `docker system df`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    pub count: u64,
    pub active: u64,
    pub size: u64,
    pub reclaimable: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    pub images: Usage,
    pub containers: Usage,
    pub volumes: Usage,
    pub build_cache: Usage,
}

impl Totals {
    /// Lo que ocupa Docker en total.
    pub fn size(&self) -> u64 {
        self.images.size + self.containers.size + self.volumes.size + self.build_cache.size
    }

    pub fn reclaimable(&self) -> u64 {
        self.images.reclaimable
            + self.containers.reclaimable
            + self.volumes.reclaimable
            + self.build_cache.reclaimable
    }
}

/// Todo lo que ocupa Docker en un momento dado.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub images: Vec<Image>,
    pub containers: Vec<Container>,
    pub volumes: Vec<Volume>,
    pub build_cache: Vec<CacheEntry>,
    pub totals: Totals,
    pub daemon: Daemon,
}

/// Daemon del que se leyó: su versión, si la dio, y su dirección.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Daemon {
    pub version: Option<String>,
    /// Socket, named pipe o URL, sin el esquema de los sockets locales.
    pub host: String,
    /// Es Podman, con su API compatible con la de Docker (MEJORAS E6).
    pub podman: bool,
}

impl Daemon {
    /// `unix:///var/run/docker.sock` se muestra como `/var/run/docker.sock`.
    pub fn new(version: Option<String>, host: &str) -> Self {
        let host = host.strip_prefix("unix://").unwrap_or(host);
        Self {
            version,
            podman: host.contains("podman"),
            host: host.to_owned(),
        }
    }

    /// «Docker» o «Podman», igual en todos los idiomas.
    pub fn engine_name(&self) -> &'static str {
        if self.podman {
            "Podman"
        } else {
            "Docker"
        }
    }
}

impl Snapshot {
    /// Marca en cada imagen los contenedores que la usan.
    pub fn link_containers(&mut self) {
        for image in &mut self.images {
            let users = self.containers.iter().filter(|c| c.image_id == image.id);
            image.used_by = users.map(|c| c.name.clone()).collect();
        }
    }
}

impl Snapshot {
    /// Totales calculados con lo que se ve, si el daemon no los da. Las capas compartidas entre
    /// imágenes se cuentan una vez, con la mayor de ellas.
    pub fn estimate_totals(&self) -> Totals {
        let usage = |items: &mut dyn Iterator<Item = (u64, bool)>| {
            let mut usage = Usage::default();
            for (size, in_use) in items {
                usage.count += 1;
                usage.size += size;
                if in_use {
                    usage.active += 1;
                } else {
                    usage.reclaimable += size;
                }
            }
            usage
        };
        let shared = self.images.iter().filter_map(|image| image.shared_size);
        let mut images = usage(
            &mut self
                .images
                .iter()
                .map(|image| (image.unique_size(), image.is_in_use())),
        );
        images.size += shared.max().unwrap_or(0);
        Totals {
            images,
            containers: usage(
                &mut self
                    .containers
                    .iter()
                    .map(|c| (c.size, !c.state.is_stopped())),
            ),
            volumes: usage(
                &mut self
                    .volumes
                    .iter()
                    .map(|v| (v.size.unwrap_or(0), v.is_in_use())),
            ),
            build_cache: usage(
                &mut self
                    .build_cache
                    .iter()
                    .map(|entry| (entry.size, entry.in_use)),
            ),
        }
    }
}

fn short_id(id: &str) -> &str {
    let id = id.strip_prefix("sha256:").unwrap_or(id);
    id.get(..12).unwrap_or(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(id: &str, tags: &[&str]) -> Image {
        Image {
            id: id.into(),
            tags: tags.iter().map(|t| t.to_string()).collect(),
            size: 100,
            shared_size: Some(30),
            created: 0,
            used_by: Vec::new(),
        }
    }

    #[test]
    fn short_id_drops_the_digest_prefix() {
        let image = image("sha256:0123456789abcdef0123", &[]);
        assert_eq!(image.short_id(), "0123456789ab");
        assert_eq!(short_id("abc"), "abc");
    }

    #[test]
    fn an_image_without_tags_is_dangling() {
        let dangling = image("a", &[]);
        assert!(dangling.is_dangling());
        assert_eq!(dangling.name(), "<none>:<none>");
        assert!(!image("b", &["node:22"]).is_dangling());
    }

    #[test]
    fn unique_size_excludes_the_shared_part() {
        assert_eq!(image("a", &[]).unique_size(), 70);
    }

    #[test]
    fn a_volume_with_unknown_links_counts_as_in_use() {
        let mut volume = Volume {
            name: "v".into(),
            driver: "local".into(),
            size: None,
            links: None,
            created: None,
        };
        assert!(volume.is_in_use());
        volume.links = Some(0);
        assert!(!volume.is_in_use());
    }

    #[test]
    fn only_inactive_containers_are_stopped() {
        assert!(ContainerState::parse("exited").is_stopped());
        assert!(ContainerState::parse("Created").is_stopped());
        assert!(!ContainerState::parse("running").is_stopped());
        assert!(!ContainerState::parse("paused").is_stopped());
        assert!(!ContainerState::parse("weird").is_stopped());
    }
}
