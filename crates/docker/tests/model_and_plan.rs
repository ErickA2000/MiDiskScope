//! Modelo y planes a través de la API pública del crate.

use midiskscope_docker::{
    CacheEntry, Container, ContainerState, Daemon, DockerPlan, Image, QuickClean, Snapshot, Target,
    Totals, Usage, Volume,
};

fn image(id: &str, size: u64, shared: Option<u64>, used_by: &[&str]) -> Image {
    Image {
        id: id.into(),
        tags: vec![format!("{id}:latest")],
        size,
        shared_size: shared,
        created: 0,
        used_by: used_by.iter().map(|n| n.to_string()).collect(),
    }
}

fn container(name: &str, image_id: &str, state: ContainerState, size: u64) -> Container {
    Container {
        id: format!("id-{name}"),
        name: name.into(),
        image: "img".into(),
        image_id: image_id.into(),
        state,
        status: String::new(),
        size,
        created: 0,
    }
}

fn volume(name: &str, size: Option<u64>, links: Option<u64>) -> Volume {
    Volume {
        name: name.into(),
        driver: "local".into(),
        size,
        links,
        created: None,
    }
}

fn cache(size: u64, in_use: bool) -> CacheEntry {
    CacheEntry {
        id: "c".into(),
        kind: "regular".into(),
        description: String::new(),
        size,
        in_use,
        shared: false,
        last_used: None,
    }
}

#[test]
fn link_containers_marks_every_container_of_each_image() {
    let mut snapshot = Snapshot {
        images: vec![image("a", 10, None, &["stale"]), image("b", 10, None, &[])],
        containers: vec![
            container("one", "a", ContainerState::Running, 0),
            container("two", "a", ContainerState::Exited, 0),
        ],
        ..Snapshot::default()
    };
    snapshot.link_containers();
    assert_eq!(snapshot.images[0].used_by, ["one", "two"]);
    assert!(snapshot.images[1].used_by.is_empty(), "sin contenedores");
}

#[test]
fn link_containers_clears_a_stale_user_and_ignores_unknown_images() {
    let mut snapshot = Snapshot {
        images: vec![image("a", 10, None, &["gone"])],
        containers: vec![container("x", "other", ContainerState::Running, 0)],
        ..Snapshot::default()
    };
    snapshot.link_containers();
    assert!(snapshot.images[0].used_by.is_empty());
}

#[test]
fn estimate_totals_of_an_empty_snapshot_is_zero() {
    assert_eq!(Snapshot::default().estimate_totals(), Totals::default());
}

#[test]
fn estimate_totals_counts_each_kind_and_what_is_reclaimable() {
    let snapshot = Snapshot {
        images: vec![
            image("used", 100, Some(30), &["api"]),
            image("free", 60, Some(20), &[]),
        ],
        containers: vec![
            container("api", "used", ContainerState::Running, 5),
            container("old", "free", ContainerState::Exited, 7),
        ],
        volumes: vec![
            volume("db", Some(1000), Some(1)),
            volume("scratch", Some(500), Some(0)),
            volume("unknown", None, None),
        ],
        build_cache: vec![cache(200, false), cache(50, true)],
        ..Snapshot::default()
    };
    let totals = snapshot.estimate_totals();
    // Tamaño único (70 + 40) más la mayor parte compartida (30), contada una vez.
    assert_eq!(
        totals.images,
        Usage {
            count: 2,
            active: 1,
            size: 140,
            reclaimable: 40
        }
    );
    assert_eq!(
        totals.containers,
        Usage {
            count: 2,
            active: 1,
            size: 12,
            reclaimable: 7
        }
    );
    assert_eq!(
        totals.volumes,
        Usage {
            count: 3,
            active: 2,
            size: 1500,
            reclaimable: 500
        }
    );
    assert_eq!(
        totals.build_cache,
        Usage {
            count: 2,
            active: 1,
            size: 250,
            reclaimable: 200
        }
    );
    assert_eq!(totals.reclaimable(), 40 + 7 + 500 + 200);
}

#[test]
fn estimate_totals_without_shared_sizes_adds_nothing_extra() {
    let snapshot = Snapshot {
        images: vec![image("a", 100, None, &[])],
        ..Snapshot::default()
    };
    assert_eq!(snapshot.estimate_totals().images.size, 100);
}

#[test]
fn describe_names_every_kind_of_target() {
    let tagged = Target::Image {
        id: "sha256:abc".into(),
        tags: vec!["node:22".into(), "node:lts".into()],
    };
    assert_eq!(tagged.describe(), "imagen node:22, node:lts");
    let dangling = Target::Image {
        id: "sha256:abc".into(),
        tags: Vec::new(),
    };
    assert_eq!(dangling.describe(), "imagen sha256:abc");
    let container = Target::Container {
        id: "1".into(),
        name: "api".into(),
    };
    assert_eq!(container.describe(), "contenedor api");
    assert_eq!(
        Target::Volume { name: "db".into() }.describe(),
        "volumen db"
    );
    assert_eq!(Target::BuildCache.describe(), "caché de build");
}

#[test]
fn every_quick_clean_of_an_empty_snapshot_is_empty() {
    let snapshot = Snapshot::default();
    for clean in QuickClean::ALL {
        assert!(DockerPlan::quick(&snapshot, clean).is_empty(), "{clean:?}");
    }
}

#[test]
fn the_build_cache_quick_clean_needs_something_reclaimable() {
    let all_in_use = Snapshot {
        build_cache: vec![cache(300, true)],
        ..Snapshot::default()
    };
    assert!(DockerPlan::quick(&all_in_use, QuickClean::BuildCache).is_empty());

    let reclaimable = Snapshot {
        build_cache: vec![cache(300, false)],
        totals: Totals {
            build_cache: Usage {
                reclaimable: 300,
                ..Usage::default()
            },
            ..Totals::default()
        },
        ..Snapshot::default()
    };
    let plan = DockerPlan::quick(&reclaimable, QuickClean::BuildCache);
    assert_eq!(plan.total_size(), 300);
    assert!(!plan.is_high_risk());
}

#[test]
fn an_empty_plan_has_no_size_and_is_not_high_risk() {
    let plan = DockerPlan::default();
    assert!(plan.is_empty());
    assert_eq!(plan.total_size(), 0);
    assert!(!plan.is_high_risk());
}

#[test]
fn daemon_host_drops_the_unix_scheme_only() {
    let local = Daemon::new(Some("27.4.1".into()), "unix:///var/run/docker.sock");
    assert_eq!(local.host, "/var/run/docker.sock");
    assert_eq!(local.version.as_deref(), Some("27.4.1"));
    let pipe = Daemon::new(None, "npipe:////./pipe/docker_engine");
    assert_eq!(pipe.host, "npipe:////./pipe/docker_engine");
    let tcp = Daemon::new(None, "tcp://10.0.0.2:2375");
    assert_eq!(tcp.host, "tcp://10.0.0.2:2375");
}

#[test]
fn totals_size_adds_every_kind() {
    let usage = |size| Usage {
        size,
        ..Usage::default()
    };
    let totals = Totals {
        images: usage(1),
        containers: usage(20),
        volumes: usage(300),
        build_cache: usage(4000),
    };
    assert_eq!(totals.size(), 4321);
}
