//! `docker`: espacio de Docker, solo lectura.

use midiskscope_docker::{Availability, Engine as _, LoadError, Totals, Usage};
use serde_json::{json, Value};

use crate::app_settings::ToolPaths;
use crate::output::{size, Table};
use crate::text::{t, tr};
use crate::Common;

pub fn run(common: Common) -> crate::Result {
    let snapshot = ToolPaths::load()
        .docker()
        .snapshot()
        .map_err(|error| match error {
            LoadError::Unavailable(availability) => t(unavailable(availability)),
            LoadError::Failed(message) => message,
        })?;
    if common.json {
        println!("{:#}", totals_json(&snapshot.totals));
    } else {
        print!("{}", totals_table(&snapshot.totals));
    }
    Ok(())
}

fn unavailable(availability: Availability) -> &'static str {
    match availability {
        Availability::NotInstalled => "docker-not-installed",
        Availability::DaemonStopped => "docker-stopped",
        Availability::PermissionDenied => "docker-permission",
        Availability::Available => "docker-no-answer",
    }
}

fn rows(totals: &Totals) -> [(&'static str, &Usage); 4] {
    [
        ("images", &totals.images),
        ("containers", &totals.containers),
        ("volumes", &totals.volumes),
        ("build_cache", &totals.build_cache),
    ]
}

pub fn totals_table(totals: &Totals) -> String {
    let mut table = Table::new(&[
        ("col-type", false),
        ("col-total", true),
        ("col-active", true),
        ("col-size", true),
        ("col-reclaimable", true),
    ]);
    for (name, usage) in rows(totals) {
        table.row(vec![
            t(&format!("docker-{}", name.replace('_', "-"))),
            usage.count.to_string(),
            usage.active.to_string(),
            size(usage.size),
            size(usage.reclaimable),
        ]);
    }
    let total = tr(
        "docker-total",
        [
            ("size", size(totals.size()).into()),
            ("reclaimable", size(totals.reclaimable()).into()),
        ],
    );
    format!("{}\n{total}\n", table.render())
}

fn totals_json(totals: &Totals) -> Value {
    let mut value = json!({
        "size": totals.size(),
        "reclaimable": totals.reclaimable(),
    });
    for (name, usage) in rows(totals) {
        value[name] = json!({
            "count": usage.count,
            "active": usage.active,
            "size": usage.size,
            "reclaimable": usage.reclaimable,
        });
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    fn totals() -> Totals {
        let usage = |count, size| Usage {
            count,
            active: 1,
            size,
            reclaimable: size / 2,
        };
        Totals {
            images: usage(3, 4096),
            containers: usage(2, 2048),
            volumes: usage(1, 1024),
            build_cache: usage(5, 0),
        }
    }

    #[test]
    fn shows_every_kind_and_the_totals() {
        let totals = totals();
        let text = totals_table(&totals);
        assert!(text.contains("build cache"), "{text}");
        assert!(text.ends_with(&format!(
            "Total: {} · reclaimable {}\n",
            size(totals.size()),
            size(totals.reclaimable())
        )));
        let json = totals_json(&totals);
        assert_eq!(json["images"]["count"], 3);
        assert_eq!(json["size"], totals.size());
    }

    #[test]
    fn every_unavailable_state_has_a_message() {
        for availability in [
            Availability::NotInstalled,
            Availability::DaemonStopped,
            Availability::PermissionDenied,
        ] {
            assert!(!unavailable(availability).is_empty());
        }
    }
}
