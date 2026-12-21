use std::sync::Mutex;

use super::*;
use crate::engine::LoadError;
use crate::model::{Availability, CacheEntry, ContainerState, Totals, Usage};

/// Motor que anota lo que se le pide y falla con los nombres de `failing`.
#[derive(Default)]
struct Fake {
    removed: Mutex<Vec<Target>>,
    failing: Vec<Target>,
}

impl Engine for Fake {
    fn availability(&self) -> Availability {
        Availability::Available
    }

    fn snapshot(&self) -> Result<Snapshot, LoadError> {
        Ok(Snapshot::default())
    }

    fn remove(&self, target: &Target) -> Result<Option<u64>, String> {
        if self.failing.contains(target) {
            return Err("conflict".into());
        }
        self.removed.lock().unwrap().push(target.clone());
        Ok(matches!(target, Target::BuildCache).then_some(7))
    }
}

fn image(id: &str, tags: &[&str], used_by: &[&str]) -> Image {
    Image {
        id: id.into(),
        tags: tags.iter().map(|t| t.to_string()).collect(),
        size: 100,
        shared_size: Some(40),
        created: 0,
        used_by: used_by.iter().map(|t| t.to_string()).collect(),
    }
}

fn container(id: &str, state: ContainerState) -> Container {
    Container {
        id: id.into(),
        name: format!("{id}-name"),
        image: "img".into(),
        image_id: "img".into(),
        state,
        status: String::new(),
        size: 10,
        created: 0,
    }
}

fn volume(name: &str, links: Option<u64>) -> Volume {
    Volume {
        name: name.into(),
        driver: "local".into(),
        size: Some(1000),
        links,
        created: None,
    }
}

fn snapshot() -> Snapshot {
    Snapshot {
        images: vec![
            image("used", &["node:22"], &["api"]),
            image("tagged", &["postgres:16"], &[]),
            image("dangling", &[], &[]),
            image("dangling-used", &[], &["old"]),
        ],
        containers: vec![
            container("running", ContainerState::Running),
            container("exited", ContainerState::Exited),
            container("created", ContainerState::Created),
        ],
        volumes: vec![
            volume("in-use", Some(1)),
            volume("free", Some(0)),
            volume("unknown", None),
        ],
        build_cache: vec![CacheEntry {
            id: "c".into(),
            kind: "regular".into(),
            description: String::new(),
            size: 500,
            in_use: false,
            shared: false,
            last_used: None,
        }],
        totals: Totals {
            build_cache: Usage {
                reclaimable: 500,
                ..Usage::default()
            },
            ..Totals::default()
        },
        daemon: Default::default(),
    }
}

fn ids(plan: &DockerPlan) -> Vec<String> {
    plan.removals
        .iter()
        .map(|removal| match &removal.target {
            Target::Image { id, .. } => id.clone(),
            Target::Container { id, .. } => id.clone(),
            Target::Volume { name } => name.clone(),
            Target::BuildCache => "cache".into(),
        })
        .collect()
}

#[test]
fn quick_cleans_never_include_what_is_in_use() {
    let snapshot = snapshot();
    let plan = |clean| ids(&DockerPlan::quick(&snapshot, clean));
    assert_eq!(plan(QuickClean::DanglingImages), ["dangling"]);
    assert_eq!(plan(QuickClean::UnusedImages), ["tagged", "dangling"]);
    assert_eq!(plan(QuickClean::StoppedContainers), ["exited", "created"]);
    assert_eq!(plan(QuickClean::UnusedVolumes), ["free"]);
    assert_eq!(plan(QuickClean::BuildCache), ["cache"]);
}

#[test]
fn only_volumes_are_high_risk() {
    let snapshot = snapshot();
    assert!(DockerPlan::quick(&snapshot, QuickClean::UnusedVolumes).is_high_risk());
    assert!(!DockerPlan::quick(&snapshot, QuickClean::UnusedImages).is_high_risk());
}

#[test]
fn an_image_frees_only_its_unique_size() {
    let plan = DockerPlan::quick(&snapshot(), QuickClean::DanglingImages);
    assert_eq!(plan.total_size(), 60);
}

#[test]
fn containers_are_removed_before_images_and_duplicates_once() {
    let snapshot = snapshot();
    let image = Removal::image(&snapshot.images[1]).unwrap();
    let container = Removal::container(&snapshot.containers[1]).unwrap();
    let plan = DockerPlan::new(vec![image.clone(), container.clone(), image]);
    assert_eq!(ids(&plan), ["exited", "tagged"]);
}

#[test]
fn execute_reports_removed_failed_and_freed() {
    let snapshot = snapshot();
    let mut removals = DockerPlan::quick(&snapshot, QuickClean::UnusedImages).removals;
    removals.extend(DockerPlan::quick(&snapshot, QuickClean::BuildCache).removals);
    let failing = removals[0].target.clone();
    let engine = Fake {
        failing: vec![failing.clone()],
        ..Fake::default()
    };
    let mut steps = Vec::new();
    let report = execute(
        &engine,
        DockerPlan::new(removals),
        &CancelToken::new(),
        &mut |done| steps.push(done),
    );
    assert_eq!(report.failed.len(), 1);
    assert_eq!(report.failed[0].0.target, failing);
    assert_eq!(report.removed.len(), 2);
    // 60 de la imagen huérfana + 7 que informa Docker de la caché.
    assert_eq!(report.freed, 67);
    assert_eq!(steps, [1, 2, 3]);
}

#[test]
fn execute_stops_when_cancelled() {
    let engine = Fake::default();
    let cancel = CancelToken::new();
    cancel.cancel();
    let plan = DockerPlan::quick(&snapshot(), QuickClean::UnusedImages);
    let report = execute(&engine, plan, &cancel, &mut |_| {});
    assert!(report.removed.is_empty());
    assert_eq!(report.cancelled.len(), 2);
    assert!(engine.removed.lock().unwrap().is_empty());
}
