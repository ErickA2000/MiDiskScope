//! Columnas de cada pestaña y contenido de sus celdas.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{AnyElement, App, Hsla, IntoElement, SharedString};
use midiskscope_docker::{ContainerState, Snapshot};

use super::table::{SortColumn, Tab};
use super::DockerView;
use crate::format;
use crate::i18n::{t, tr};
use crate::theme::DesignTokens as _;
use crate::ui_kit::badge;

/// Cómo se pinta una columna.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Ocupa lo que sobre y se corta con puntos suspensivos.
    Name,
    /// Texto secundario.
    Secondary,
    /// Identificador en monoespaciada.
    Mono,
    /// Tamaño, a la derecha y en negrita.
    Size,
    /// Número secundario, a la derecha.
    Number,
    /// Fecha relativa, con la exacta en el tooltip.
    Date,
    /// Etiqueta de estado.
    Status,
}

/// Columna: clave del texto, ancho (`None` ocupa el resto), orden que activa y estilo.
pub struct Column {
    pub key: &'static str,
    pub width: Option<f32>,
    pub sort: Option<SortColumn>,
    pub kind: Kind,
}

const fn column(
    key: &'static str,
    width: Option<f32>,
    sort: Option<SortColumn>,
    kind: Kind,
) -> Column {
    Column {
        key,
        width,
        sort,
        kind,
    }
}

const SIZE: Option<f32> = Some(90.);
const DATE: Option<f32> = Some(110.);
const STATUS: Option<f32> = Some(160.);

use Kind::*;
use SortColumn::{Created, Name as ByName, Size as BySize};

const IMAGES: &[Column] = &[
    column("docker-col-repo-tag", None, Some(ByName), Name),
    column("docker-col-id", Some(110.), None, Mono),
    column("col-size", SIZE, Some(BySize), Size),
    column("docker-col-shared", Some(110.), None, Number),
    column("docker-col-created-image", DATE, Some(Created), Date),
    column("docker-col-status", STATUS, None, Status),
];
const CONTAINERS: &[Column] = &[
    column("col-name", None, Some(ByName), Name),
    column("docker-col-image", Some(180.), None, Secondary),
    column("col-size", SIZE, Some(BySize), Size),
    column("docker-col-created", DATE, Some(Created), Date),
    column("docker-col-status", STATUS, None, Status),
];
const VOLUMES: &[Column] = &[
    column("col-name", None, Some(ByName), Name),
    column("docker-col-driver", Some(90.), None, Secondary),
    column("col-size", SIZE, Some(BySize), Size),
    column("docker-col-created", DATE, Some(Created), Date),
    column("docker-col-status", STATUS, None, Status),
];
const BUILD_CACHE: &[Column] = &[
    column("docker-col-description", None, Some(ByName), Name),
    column("docker-col-type", Some(140.), None, Secondary),
    column("col-size", SIZE, Some(BySize), Size),
    column("docker-col-last-used", DATE, Some(Created), Date),
    column("docker-col-status", STATUS, None, Status),
];

pub fn columns(tab: Tab) -> &'static [Column] {
    match tab {
        Tab::Images => IMAGES,
        Tab::Containers => CONTAINERS,
        Tab::Volumes => VOLUMES,
        Tab::BuildCache => BUILD_CACHE,
    }
}

/// Celda: su contenido, el tooltip (la fecha exacta) y si va atenuada.
pub struct Cell {
    pub content: AnyElement,
    pub hint: Option<SharedString>,
    pub is_dim: bool,
}

impl Cell {
    fn text(text: impl Into<SharedString>) -> Self {
        Self {
            content: text.into().into_any_element(),
            hint: None,
            is_dim: false,
        }
    }

    fn dim(mut self, is_dim: bool) -> Self {
        self.is_dim = is_dim;
        self
    }

    fn date((text, exact): (SharedString, Option<SharedString>)) -> Self {
        Self {
            hint: exact,
            ..Self::text(text)
        }
    }

    fn element(element: AnyElement) -> Self {
        Self {
            content: element,
            hint: None,
            is_dim: false,
        }
    }
}

impl DockerView {
    /// Una celda por columna de [`columns`], en el mismo orden.
    pub(super) fn cells(&self, snapshot: &Snapshot, index: usize, cx: &App) -> Vec<Cell> {
        let theme = cx.theme();
        let (accent, secondary) = (theme.accent_text(), theme.text_secondary());
        let date = |timestamp: Option<i64>| -> (SharedString, Option<SharedString>) {
            match timestamp.filter(|t| *t > 0) {
                Some(t) => (
                    format::relative_date(t, cx),
                    Some(format::exact_date(t, cx)),
                ),
                None => ("—".into(), None),
            }
        };
        let size = |bytes: Option<u64>| -> SharedString {
            bytes.map_or("—".into(), |bytes| format::size(bytes, cx).into())
        };
        let status =
            |text: SharedString, color: Hsla| Cell::element(badge(text, color).into_any_element());
        let key = |key: &str| t(key, cx);
        match self.tab {
            Tab::Images => {
                let image = &snapshot.images[index];
                let state = match image.used_by.first() {
                    Some(name) => status(
                        tr("docker-in-use-by", [("name", name.clone().into())], cx),
                        accent,
                    ),
                    None if image.is_in_use() => status(key("docker-in-use"), accent),
                    None if image.is_dangling() => status(key("docker-dangling"), theme.warning),
                    None => status(key("docker-unused"), secondary),
                };
                vec![
                    Cell::text(image.name().to_owned()).dim(image.is_dangling()),
                    Cell::text(image.short_id().to_owned()),
                    Cell::text(size(Some(image.size))),
                    Cell::text(size(image.shared_size)),
                    Cell::date(date(Some(image.created))),
                    state,
                ]
            }
            Tab::Containers => {
                let container = &snapshot.containers[index];
                let (state, color) = match container.state {
                    ContainerState::Running => ("docker-state-running", accent),
                    ContainerState::Paused | ContainerState::Restarting => {
                        ("docker-state-paused", theme.warning)
                    }
                    ContainerState::Dead => ("docker-state-dead", theme.error_text()),
                    ContainerState::Created => ("docker-state-created", secondary),
                    ContainerState::Exited | ContainerState::Other => {
                        ("docker-state-exited", secondary)
                    }
                };
                vec![
                    Cell::text(container.name.clone()),
                    Cell::text(container.image.clone()),
                    Cell::text(size(Some(container.size))),
                    Cell::date(date(Some(container.created))),
                    status(key(state), color),
                ]
            }
            Tab::Volumes => {
                let volume = &snapshot.volumes[index];
                let state = if volume.links.is_none() {
                    status(key("docker-unknown"), secondary)
                } else if volume.is_in_use() {
                    status(key("docker-in-use"), accent)
                } else {
                    status(key("docker-unused"), secondary)
                };
                vec![
                    Cell::text(volume.name.clone()),
                    Cell::text(volume.driver.clone()),
                    Cell::text(size(volume.size)),
                    Cell::date(date(volume.created)),
                    state,
                ]
            }
            Tab::BuildCache => {
                let entry = &snapshot.build_cache[index];
                let state = if entry.in_use {
                    status(key("docker-in-use"), accent)
                } else if entry.shared {
                    status(key("docker-shared"), secondary)
                } else {
                    status(key("docker-unused"), secondary)
                };
                let description = if entry.description.is_empty() {
                    entry.id.clone()
                } else {
                    entry.description.clone()
                };
                vec![
                    Cell::text(description),
                    Cell::text(entry.kind.clone()),
                    Cell::text(size(Some(entry.size))),
                    Cell::date(date(entry.last_used)),
                    state,
                ]
            }
        }
    }
}
