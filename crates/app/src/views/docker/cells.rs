//! Contenido de las celdas de cada pestaña.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{AnyElement, App, Hsla, IntoElement, SharedString};
use midiskscope_docker::{ContainerState, Snapshot};

use super::table::Tab;
use super::DockerView;
use crate::format;
use crate::i18n::t;
use crate::theme::DesignTokens as _;
use crate::ui_kit::badge;

impl DockerView {
    /// Contenido de las columnas: nombre, segunda columna, tamaño, fecha (y su tooltip), estado.
    pub(super) fn cells(&self, snapshot: &Snapshot, index: usize, cx: &App) -> [Cell; 5] {
        let theme = cx.theme();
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
        let status = |key: &str, color: Hsla| badge(t(key, cx), color).into_any_element();
        match self.tab {
            Tab::Images => {
                let image = &snapshot.images[index];
                let state = if image.is_in_use() {
                    status("docker-in-use", theme.success)
                } else if image.is_dangling() {
                    status("docker-dangling", theme.warning)
                } else {
                    status("docker-unused", theme.text_secondary())
                };
                [
                    Cell::text(image.name().to_owned()),
                    Cell::text(image.short_id().to_owned()),
                    Cell::text(size(Some(image.size))),
                    Cell::date(date(Some(image.created))),
                    Cell::element(state),
                ]
            }
            Tab::Containers => {
                let container = &snapshot.containers[index];
                let (key, color) = match container.state {
                    ContainerState::Running => ("docker-state-running", theme.success),
                    ContainerState::Paused | ContainerState::Restarting => {
                        ("docker-state-paused", theme.warning)
                    }
                    ContainerState::Dead => ("docker-state-dead", theme.error_text()),
                    ContainerState::Created => ("docker-state-created", theme.text_secondary()),
                    ContainerState::Exited | ContainerState::Other => {
                        ("docker-state-exited", theme.text_secondary())
                    }
                };
                [
                    Cell::text(container.name.clone()),
                    Cell::text(container.image.clone()),
                    Cell::text(size(Some(container.size))),
                    Cell::date(date(Some(container.created))),
                    Cell::element(status(key, color)),
                ]
            }
            Tab::Volumes => {
                let volume = &snapshot.volumes[index];
                let state = if volume.links.is_none() {
                    status("docker-unknown", theme.text_secondary())
                } else if volume.is_in_use() {
                    status("docker-in-use", theme.success)
                } else {
                    status("docker-unused", theme.warning)
                };
                [
                    Cell::text(volume.name.clone()),
                    Cell::text(volume.driver.clone()),
                    Cell::text(size(volume.size)),
                    Cell::date(date(volume.created)),
                    Cell::element(state),
                ]
            }
            Tab::BuildCache => {
                let entry = &snapshot.build_cache[index];
                let state = if entry.in_use {
                    status("docker-in-use", theme.success)
                } else if entry.shared {
                    status("docker-shared", theme.text_secondary())
                } else {
                    status("docker-unused", theme.warning)
                };
                let description = if entry.description.is_empty() {
                    entry.id.clone()
                } else {
                    entry.description.clone()
                };
                [
                    Cell::text(description),
                    Cell::text(entry.kind.clone()),
                    Cell::text(size(Some(entry.size))),
                    Cell::date(date(entry.last_used)),
                    Cell::element(state),
                ]
            }
        }
    }
}

/// Celda: su contenido y, para las fechas, la fecha exacta del tooltip.
pub(super) struct Cell(pub AnyElement, pub Option<SharedString>);

impl Cell {
    fn text(text: impl Into<SharedString>) -> Self {
        Self(text.into().into_any_element(), None)
    }

    fn date((text, exact): (SharedString, Option<SharedString>)) -> Self {
        Self(text.into_any_element(), exact)
    }

    fn element(element: AnyElement) -> Self {
        Self(element, None)
    }
}

impl IntoElement for Cell {
    type Element = AnyElement;

    fn into_element(self) -> AnyElement {
        self.0
    }
}
