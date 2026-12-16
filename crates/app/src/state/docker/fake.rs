//! Docker falso para los tests: nunca se habla con el daemon del equipo.

use std::sync::Mutex;

use midiskscope_docker::{
    Availability, CacheEntry, Container, ContainerState, Daemon, Engine, Image, LoadError,
    Snapshot, Target, Totals, Usage, VirtualDisk, Volume,
};

/// Devuelve `snapshot` y, al borrar, quita el elemento de él.
pub struct FakeEngine {
    pub result: Mutex<Result<Snapshot, LoadError>>,
    pub removed: Mutex<Vec<Target>>,
    /// Discos virtuales que "hay en el equipo" (E6).
    pub disks: Mutex<Vec<VirtualDisk>>,
}

impl FakeEngine {
    pub fn new(result: Result<Snapshot, LoadError>) -> Self {
        Self {
            result: Mutex::new(result),
            removed: Mutex::new(Vec::new()),
            disks: Mutex::new(Vec::new()),
        }
    }
}

impl Engine for FakeEngine {
    fn availability(&self) -> Availability {
        match &*self.result.lock().unwrap() {
            Err(LoadError::Unavailable(availability)) => *availability,
            _ => Availability::Available,
        }
    }

    fn snapshot(&self) -> Result<Snapshot, LoadError> {
        self.result.lock().unwrap().clone()
    }

    fn virtual_disks(&self) -> Vec<VirtualDisk> {
        self.disks.lock().unwrap().clone()
    }

    fn remove(&self, target: &Target) -> Result<Option<u64>, String> {
        let mut result = self.result.lock().unwrap();
        let snapshot = result.as_mut().map_err(|error| error.to_string())?;
        match target {
            Target::Image { id, .. } => snapshot.images.retain(|image| &image.id != id),
            Target::Container { id, .. } => snapshot.containers.retain(|c| &c.id != id),
            Target::Volume { name } => snapshot.volumes.retain(|v| &v.name != name),
            Target::BuildCache => snapshot.build_cache.retain(|entry| entry.in_use),
        }
        self.removed.lock().unwrap().push(target.clone());
        Ok(None)
    }
}

fn image(id: &str, tags: &[&str], size: u64, used_by: &[&str]) -> Image {
    Image {
        id: id.into(),
        tags: tags.iter().map(|t| t.to_string()).collect(),
        size,
        shared_size: Some(0),
        created: 1_700_000_000,
        used_by: used_by.iter().map(|t| t.to_string()).collect(),
    }
}

fn container(id: &str, state: ContainerState, size: u64) -> Container {
    Container {
        id: id.into(),
        name: id.into(),
        image: "node:22".into(),
        image_id: "img-node".into(),
        state,
        status: String::new(),
        size,
        created: 1_700_000_000,
    }
}

fn volume(name: &str, size: u64, links: u64) -> Volume {
    Volume {
        name: name.into(),
        driver: "local".into(),
        size: Some(size),
        links: Some(links),
        created: Some(1_700_000_000),
    }
}

/// node:22 (en uso, 100), postgres:16 (40), huérfana (30); api (en marcha, 5), old (parado,
/// 7); db (en uso, 1000), scratch (500); caché de build 200 reclamable.
pub fn snapshot() -> Snapshot {
    let usage = |size, reclaimable| Usage {
        count: 1,
        active: 0,
        size,
        reclaimable,
    };
    Snapshot {
        images: vec![
            image("img-node", &["node:22"], 100, &["api"]),
            image("img-pg", &["postgres:16"], 40, &[]),
            image("img-none", &[], 30, &[]),
        ],
        containers: vec![
            container("api", ContainerState::Running, 5),
            container("old", ContainerState::Exited, 7),
        ],
        volumes: vec![volume("db", 1000, 1), volume("scratch", 500, 0)],
        build_cache: vec![CacheEntry {
            id: "cache".into(),
            kind: "regular".into(),
            description: "RUN npm ci".into(),
            size: 200,
            in_use: false,
            shared: false,
            last_used: Some(1_700_000_000),
        }],
        totals: Totals {
            images: usage(170, 70),
            containers: usage(12, 7),
            volumes: usage(1500, 500),
            build_cache: usage(200, 200),
        },
        daemon: Daemon::new(Some("27.4.1".into()), "unix:///var/run/docker.sock"),
    }
}
