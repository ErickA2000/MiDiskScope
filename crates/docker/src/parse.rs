//! Conversión de las respuestas del daemon y de la CLI a los tipos de [`crate::model`].

use bollard::models::{ContainerSummary, ImageSummary, SystemDataUsageResponse};
use chrono::DateTime;
use serde::Deserialize;
use serde_json::Value;

use crate::model::{CacheEntry, Container, ContainerState, Image, Totals, Usage, Volume};

/// Los tamaños desconocidos llegan como `-1`.
fn known(value: i64) -> Option<u64> {
    u64::try_from(value).ok()
}

fn timestamp(date: &str) -> Option<i64> {
    DateTime::parse_from_rfc3339(date)
        .ok()
        .map(|date| date.timestamp())
}

pub fn image(summary: ImageSummary) -> Image {
    let tags = summary
        .repo_tags
        .into_iter()
        .filter(|tag| tag != "<none>:<none>")
        .collect();
    Image {
        id: summary.id,
        tags,
        size: known(summary.size).unwrap_or(0),
        shared_size: known(summary.shared_size),
        created: summary.created,
        used_by: Vec::new(),
    }
}

pub fn container(summary: ContainerSummary) -> Container {
    let id = summary.id.unwrap_or_default();
    let name = summary
        .names
        .and_then(|names| names.into_iter().next())
        .map(|name| name.trim_start_matches('/').to_owned())
        .unwrap_or_else(|| id.chars().take(12).collect());
    let state = summary.state.map(|state| state.to_string());
    Container {
        name,
        image: summary.image.unwrap_or_default(),
        image_id: summary.image_id.unwrap_or_default(),
        state: ContainerState::parse(state.as_deref().unwrap_or_default()),
        status: summary.status.unwrap_or_default(),
        size: summary.size_rw.and_then(known).unwrap_or(0),
        created: summary.created.unwrap_or(0),
        id,
    }
}

/// Lo que se lee de `/system/df`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct DiskUsage {
    pub totals: Totals,
    pub volumes: Vec<Volume>,
    pub build_cache: Vec<CacheEntry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawVolume {
    name: String,
    #[serde(default)]
    driver: String,
    created_at: Option<String>,
    usage_data: Option<RawUsageData>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawUsageData {
    size: i64,
    ref_count: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawCache {
    #[serde(rename = "ID")]
    id: Option<String>,
    #[serde(rename = "Type")]
    kind: Option<String>,
    description: Option<String>,
    in_use: Option<bool>,
    shared: Option<bool>,
    size: Option<i64>,
    last_used_at: Option<String>,
}

macro_rules! usage {
    ($usage:expr) => {
        $usage.map_or(Usage::default(), |usage| Usage {
            count: usage.total_count.and_then(known).unwrap_or(0),
            active: usage.active_count.and_then(known).unwrap_or(0),
            size: usage.total_size.and_then(known).unwrap_or(0),
            reclaimable: usage.reclaimable.and_then(known).unwrap_or(0),
        })
    };
}

fn items(items: Option<Vec<Value>>) -> impl Iterator<Item = Value> {
    items.into_iter().flatten()
}

/// Respuesta de `/system/df` con la API 1.52 o posterior. `None` si el daemon usa el formato
/// anterior, que bollard no lee.
pub fn disk_usage(response: SystemDataUsageResponse) -> Option<DiskUsage> {
    let SystemDataUsageResponse {
        image_usage,
        container_usage,
        volume_usage,
        build_cache_usage,
    } = response;
    if image_usage.is_none()
        && container_usage.is_none()
        && volume_usage.is_none()
        && build_cache_usage.is_none()
    {
        return None;
    }
    let totals = Totals {
        images: usage!(image_usage.as_ref()),
        containers: usage!(container_usage.as_ref()),
        volumes: usage!(volume_usage.as_ref()),
        build_cache: usage!(build_cache_usage.as_ref()),
    };
    let volumes = items(volume_usage.and_then(|usage| usage.items))
        .filter_map(|item| serde_json::from_value::<RawVolume>(item).ok())
        .map(|raw| Volume {
            name: raw.name,
            driver: raw.driver,
            size: raw.usage_data.as_ref().and_then(|data| known(data.size)),
            links: raw
                .usage_data
                .as_ref()
                .and_then(|data| known(data.ref_count)),
            created: raw.created_at.as_deref().and_then(timestamp),
        })
        .collect();
    let build_cache = items(build_cache_usage.and_then(|usage| usage.items))
        .filter_map(|item| serde_json::from_value::<RawCache>(item).ok())
        .map(|raw| CacheEntry {
            id: raw.id.unwrap_or_default(),
            kind: raw.kind.unwrap_or_default(),
            description: raw.description.unwrap_or_default(),
            size: raw.size.and_then(known).unwrap_or(0),
            in_use: raw.in_use.unwrap_or(false),
            shared: raw.shared.unwrap_or(false),
            last_used: raw.last_used_at.as_deref().and_then(timestamp),
        })
        .collect();
    Some(DiskUsage {
        totals,
        volumes,
        build_cache,
    })
}

/// Tamaño como lo escribe la CLI de Docker (`1.2GB`, `512kB`, `0B`), en unidades decimales.
pub fn human_size(text: &str) -> Option<u64> {
    let text = text.trim();
    let split = text
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(split);
    let number: f64 = number.parse().ok()?;
    let factor: f64 = match unit.trim().to_ascii_lowercase().as_str() {
        "" | "b" => 1.,
        "kb" => 1e3,
        "mb" => 1e6,
        "gb" => 1e9,
        "tb" => 1e12,
        "pb" => 1e15,
        _ => return None,
    };
    Some((number * factor).round() as u64)
}

/// Texto, número o booleano de un campo de la CLI, como texto.
fn field(value: &Value, key: &str) -> Option<String> {
    match value.get(key)? {
        Value::String(text) => Some(text.clone()),
        Value::Null => None,
        other => Some(other.to_string()),
    }
}

fn cli_size(value: &Value, key: &str) -> Option<u64> {
    // «1.2GB (50%)»: el porcentaje sobra.
    let text = field(value, key)?;
    human_size(text.split_whitespace().next()?)
}

fn cli_count(value: &Value, key: &str) -> Option<u64> {
    field(value, key)?.trim().parse().ok()
}

/// Salida de `docker system df --format json`: una línea JSON por tipo.
pub fn cli_totals(output: &str) -> Totals {
    let mut totals = Totals::default();
    for line in output.lines() {
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let usage = Usage {
            count: cli_count(&value, "TotalCount").unwrap_or(0),
            active: cli_count(&value, "Active").unwrap_or(0),
            size: cli_size(&value, "Size").unwrap_or(0),
            reclaimable: cli_size(&value, "Reclaimable").unwrap_or(0),
        };
        match field(&value, "Type").as_deref() {
            Some("Images") => totals.images = usage,
            Some("Containers") => totals.containers = usage,
            Some("Local Volumes") => totals.volumes = usage,
            Some("Build Cache") => totals.build_cache = usage,
            _ => {}
        }
    }
    totals
}

/// Volúmenes y caché de build de `docker system df -v --format json`.
pub fn cli_verbose(output: &str) -> (Vec<Volume>, Vec<CacheEntry>) {
    let Ok(value) = serde_json::from_str::<Value>(output.trim()) else {
        return Default::default();
    };
    let list = |key| {
        value
            .get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
    };
    let volumes = list("Volumes")
        .filter_map(|item| {
            Some(Volume {
                name: field(item, "Name")?,
                driver: field(item, "Driver").unwrap_or_default(),
                size: cli_size(item, "Size"),
                links: cli_count(item, "Links"),
                created: None,
            })
        })
        .collect();
    let cache = list("BuildCache")
        .map(|item| CacheEntry {
            id: field(item, "ID").unwrap_or_default(),
            kind: field(item, "CacheType").unwrap_or_default(),
            description: field(item, "Description").unwrap_or_default(),
            size: cli_size(item, "Size").unwrap_or(0),
            in_use: field(item, "InUse").as_deref() == Some("true"),
            shared: field(item, "Shared").as_deref() == Some("true"),
            last_used: None,
        })
        .collect();
    (volumes, cache)
}

#[cfg(test)]
#[path = "parse_tests.rs"]
mod tests;
