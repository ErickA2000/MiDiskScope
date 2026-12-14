use bollard::models::SystemDataUsageResponse;

use super::*;

fn fixture(name: &str) -> String {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/");
    std::fs::read_to_string(format!("{path}{name}")).unwrap()
}

fn response(name: &str) -> SystemDataUsageResponse {
    serde_json::from_str(&fixture(name)).unwrap()
}

#[test]
fn the_new_df_format_gives_totals_volumes_and_cache() {
    let usage = disk_usage(response("system_df.json")).unwrap();
    assert_eq!(
        usage.totals.images,
        Usage {
            count: 2,
            active: 1,
            size: 630_000_000,
            reclaimable: 450_000_000,
        }
    );
    assert_eq!(usage.totals.build_cache.reclaimable, 4_000_000);

    let names: Vec<_> = usage.volumes.iter().map(|v| v.name.as_str()).collect();
    assert_eq!(names, ["db-data", "old-cache", "remote"]);
    assert_eq!(usage.volumes[1].size, Some(3_145_728));
    assert_eq!(usage.volumes[1].links, Some(0));
    assert_eq!(usage.volumes[1].created, Some(1_704_063_600));
    // -1 significa «no se sabe».
    assert_eq!(usage.volumes[2].size, None);
    assert_eq!(usage.volumes[2].links, None);

    let cache = &usage.build_cache;
    assert_eq!(cache.len(), 2);
    assert_eq!(cache[0].kind, "regular");
    assert!(!cache[0].in_use && cache[0].shared);
    assert!(cache[1].in_use);
    assert_eq!(cache[1].last_used, None);
}

#[test]
fn the_old_df_format_is_not_read() {
    assert_eq!(disk_usage(response("system_df_old_format.json")), None);
}

#[test]
fn human_sizes_use_decimal_units() {
    assert_eq!(human_size("0B"), Some(0));
    assert_eq!(human_size("512B"), Some(512));
    assert_eq!(human_size("2.048kB"), Some(2048));
    assert_eq!(human_size("1.2GB"), Some(1_200_000_000));
    assert_eq!(human_size(" 3MB "), Some(3_000_000));
    assert_eq!(human_size("N/A"), None);
    assert_eq!(human_size("12XB"), None);
}

#[test]
fn cli_totals_read_every_type() {
    let totals = cli_totals(&fixture("cli_df.jsonl"));
    assert_eq!(totals.images.size, 630_000_000);
    assert_eq!(totals.images.reclaimable, 450_000_000);
    assert_eq!(totals.containers.count, 2);
    assert_eq!(totals.volumes.reclaimable, 3_146_000);
    assert_eq!(totals.build_cache, Usage::default());
}

#[test]
fn cli_verbose_reads_volumes_and_cache() {
    let (volumes, cache) = cli_verbose(&fixture("cli_df_verbose.json"));
    assert_eq!(volumes.len(), 3);
    assert_eq!(volumes[0].links, Some(1));
    assert_eq!(volumes[1].size, Some(3_146_000));
    assert_eq!(volumes[2].size, None);
    assert_eq!(volumes[2].links, None);
    assert!(volumes[2].is_in_use());
    assert_eq!(cache.len(), 1);
    assert_eq!(cache[0].size, 4_000_000);
    assert!(!cache[0].in_use && cache[0].shared);
}

#[test]
fn cli_output_that_is_not_json_gives_nothing() {
    assert_eq!(cli_totals("error"), Totals::default());
    assert_eq!(cli_verbose("error"), (Vec::new(), Vec::new()));
}

use bollard::models::{ContainerSummary, ContainerSummaryStateEnum, ImageSummary};

#[test]
fn an_image_summary_drops_the_none_tag_and_unknown_sizes() {
    let summary = ImageSummary {
        id: "sha256:abc".into(),
        repo_tags: vec!["<none>:<none>".into()],
        size: 500,
        shared_size: -1,
        created: 42,
        ..Default::default()
    };
    let image = image(summary);
    assert!(image.tags.is_empty() && image.is_dangling());
    assert_eq!(
        (image.size, image.shared_size, image.created),
        (500, None, 42)
    );
    assert!(image.used_by.is_empty());
}

#[test]
fn an_image_summary_keeps_real_tags_and_a_negative_size_is_zero() {
    let summary = ImageSummary {
        repo_tags: vec!["node:22".into(), "<none>:<none>".into(), "node:lts".into()],
        size: -1,
        shared_size: 0,
        ..Default::default()
    };
    let image = image(summary);
    assert_eq!(image.tags, ["node:22", "node:lts"]);
    assert_eq!((image.size, image.shared_size), (0, Some(0)));
}

#[test]
fn a_container_summary_uses_the_first_name_without_slash() {
    let summary = ContainerSummary {
        id: Some("0123456789abcdef".into()),
        names: Some(vec!["/api".into(), "/alias".into()]),
        image: Some("node:22".into()),
        image_id: Some("sha256:img".into()),
        state: Some(ContainerSummaryStateEnum::EXITED),
        status: Some("Exited (0) 3 days ago".into()),
        size_rw: Some(2048),
        created: Some(7),
        ..Default::default()
    };
    let container = container(summary);
    assert_eq!(container.name, "api");
    assert_eq!(container.id, "0123456789abcdef");
    assert_eq!(container.state, ContainerState::Exited);
    assert_eq!((container.size, container.created), (2048, 7));
    assert_eq!(container.image_id, "sha256:img");
}

#[test]
fn a_container_summary_without_data_falls_back_to_the_short_id() {
    let named = container(ContainerSummary {
        id: Some("0123456789abcdef".into()),
        ..Default::default()
    });
    assert_eq!(named.name, "0123456789ab");
    assert_eq!(named.state, ContainerState::Other);
    assert_eq!(named.size, 0);

    let empty = container(ContainerSummary {
        names: Some(Vec::new()),
        size_rw: Some(-1),
        ..Default::default()
    });
    assert_eq!(
        (empty.id.as_str(), empty.name.as_str(), empty.size),
        ("", "", 0)
    );
}

#[test]
fn human_size_rejects_empty_and_unit_only_text_and_accepts_petabytes() {
    assert_eq!(human_size(""), None);
    assert_eq!(human_size("GB"), None);
    assert_eq!(human_size("-5GB"), None);
    assert_eq!(human_size("1PB"), Some(1_000_000_000_000_000));
    assert_eq!(human_size("5"), Some(5));
    assert_eq!(human_size("1.5 kb"), Some(1500));
    assert_eq!(human_size("1.2.3GB"), None);
}

#[test]
fn cli_totals_ignore_unknown_types_and_broken_lines() {
    let totals = cli_totals("not json\n{\"Type\":\"Other\",\"Size\":\"1GB\"}\n\n");
    assert_eq!(totals, Totals::default());
}

#[test]
fn cli_totals_read_a_size_with_a_percentage() {
    let line = r#"{"Type":"Images","TotalCount":"3","Active":2,"Size":"1.5GB","Reclaimable":"500MB (33%)"}"#;
    let usage = cli_totals(line).images;
    assert_eq!(usage.count, 3);
    assert_eq!(usage.active, 2);
    assert_eq!(usage.size, 1_500_000_000);
    assert_eq!(usage.reclaimable, 500_000_000);
}
