//! Pestañas Imágenes / Contenedores / Volúmenes / Caché de build, con tablas ordenables.

use std::cmp::Ordering;
use std::ops::Range;

use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::tab::{Tab as TabItem, TabBar};
use gpui_kit::component::{ActiveTheme as _, Disableable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, uniform_list, AnyElement, App, Context, Div, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement, SharedString, StatefulInteractiveElement as _, Styled, Window,
};
use midiskscope_docker::{Removal, Snapshot, Target};

use super::DockerView;
use crate::i18n::{t, tr};
use crate::theme::DesignTokens as _;
use crate::ui_kit::card;
use crate::views::tooltip;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Images,
    Containers,
    Volumes,
    BuildCache,
}

impl Tab {
    pub const ALL: [Self; 4] = [
        Self::Images,
        Self::Containers,
        Self::Volumes,
        Self::BuildCache,
    ];

    pub(super) fn index(self) -> usize {
        Self::ALL.iter().position(|tab| *tab == self).unwrap_or(0)
    }

    fn label_key(self) -> &'static str {
        match self {
            Self::Images => "docker-images",
            Self::Containers => "docker-containers",
            Self::Volumes => "docker-volumes",
            Self::BuildCache => "docker-build-cache",
        }
    }

    pub(super) fn len(self, snapshot: &Snapshot) -> usize {
        match self {
            Self::Images => snapshot.images.len(),
            Self::Containers => snapshot.containers.len(),
            Self::Volumes => snapshot.volumes.len(),
            Self::BuildCache => snapshot.build_cache.len(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortColumn {
    Name,
    Size,
    Created,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sort {
    pub column: SortColumn,
    pub descending: bool,
}

impl Default for Sort {
    fn default() -> Self {
        Self {
            column: SortColumn::Size,
            descending: true,
        }
    }
}

/// Columna: clave del texto, ancho (`None` ocupa el resto) y orden que activa.
struct Column(&'static str, Option<f32>, Option<SortColumn>);

const SIZE: f32 = 90.;
const DATE: f32 = 110.;
const STATUS: f32 = 120.;

fn columns(tab: Tab) -> [Column; 5] {
    use SortColumn::*;
    match tab {
        Tab::Images => [
            Column("col-name", None, Some(Name)),
            Column("docker-col-id", Some(110.), None),
            Column("col-size", Some(SIZE), Some(Size)),
            Column("docker-col-created", Some(DATE), Some(Created)),
            Column("docker-col-status", Some(STATUS), None),
        ],
        Tab::Containers => [
            Column("col-name", None, Some(Name)),
            Column("docker-col-image", Some(180.), None),
            Column("col-size", Some(SIZE), Some(Size)),
            Column("docker-col-created", Some(DATE), Some(Created)),
            Column("docker-col-status", Some(STATUS), None),
        ],
        Tab::Volumes => [
            Column("col-name", None, Some(Name)),
            Column("docker-col-driver", Some(90.), None),
            Column("col-size", Some(SIZE), Some(Size)),
            Column("docker-col-created", Some(DATE), Some(Created)),
            Column("docker-col-status", Some(STATUS), None),
        ],
        Tab::BuildCache => [
            Column("docker-col-description", None, Some(Name)),
            Column("docker-col-type", Some(140.), None),
            Column("col-size", Some(SIZE), Some(Size)),
            Column("docker-col-last-used", Some(DATE), Some(Created)),
            Column("docker-col-status", Some(STATUS), None),
        ],
    }
}

/// Índices de la pestaña en el orden pedido.
pub fn sorted(snapshot: &Snapshot, tab: Tab, sort: Sort) -> Vec<usize> {
    let key = |index: usize| -> (String, u64, i64) {
        match tab {
            Tab::Images => {
                let image = &snapshot.images[index];
                (image.name().to_lowercase(), image.size, image.created)
            }
            Tab::Containers => {
                let c = &snapshot.containers[index];
                (c.name.to_lowercase(), c.size, c.created)
            }
            Tab::Volumes => {
                let v = &snapshot.volumes[index];
                (
                    v.name.to_lowercase(),
                    v.size.unwrap_or(0),
                    v.created.unwrap_or(0),
                )
            }
            Tab::BuildCache => {
                let e = &snapshot.build_cache[index];
                (
                    e.description.to_lowercase(),
                    e.size,
                    e.last_used.unwrap_or(0),
                )
            }
        }
    };
    let mut rows: Vec<_> = (0..tab.len(snapshot)).map(|i| (i, key(i))).collect();
    rows.sort_by(|(_, a), (_, b)| {
        let order = match sort.column {
            SortColumn::Name => a.0.cmp(&b.0),
            SortColumn::Size => a.1.cmp(&b.1),
            SortColumn::Created => a.2.cmp(&b.2),
        };
        let order = if sort.descending {
            order.reverse()
        } else {
            order
        };
        order.then_with(|| a.0.cmp(&b.0)).then(Ordering::Equal)
    });
    rows.into_iter().map(|(index, _)| index).collect()
}

/// Una fila: qué es, si se puede borrar y, si no, por qué.
fn target(
    snapshot: &Snapshot,
    tab: Tab,
    index: usize,
    cx: &App,
) -> Option<(Target, Option<SharedString>)> {
    match tab {
        Tab::Images => {
            let image = &snapshot.images[index];
            let removal = Removal::image(image);
            let reason = image
                .used_by
                .first()
                .map(|name| tr("docker-used-by", [("name", name.clone().into())], cx));
            let target = removal.map(|r| r.target).unwrap_or(Target::Image {
                id: image.id.clone(),
                tags: image.tags.clone(),
            });
            Some((target, reason))
        }
        Tab::Containers => {
            let container = &snapshot.containers[index];
            let reason = (!container.state.is_stopped()).then(|| t("docker-running-hint", cx));
            let target = Target::Container {
                id: container.id.clone(),
                name: container.name.clone(),
            };
            Some((target, reason))
        }
        Tab::Volumes => {
            let volume = &snapshot.volumes[index];
            let reason = volume.is_in_use().then(|| t("docker-volume-used-hint", cx));
            let target = Target::Volume {
                name: volume.name.clone(),
            };
            Some((target, reason))
        }
        Tab::BuildCache => None,
    }
}

impl DockerView {
    pub(super) fn sort_by(&mut self, column: SortColumn, cx: &mut Context<Self>) {
        let sort = &mut self.sort[self.tab.index()];
        if sort.column == column {
            sort.descending = !sort.descending;
        } else {
            *sort = Sort {
                column,
                descending: column != SortColumn::Name,
            };
        }
        cx.notify();
    }

    /// Lo que se puede marcar en la pestaña actual.
    fn selectable(&self, cx: &App) -> Vec<Target> {
        let Some(snapshot) = self.snapshot(cx) else {
            return Vec::new();
        };
        (0..self.tab.len(&snapshot))
            .filter_map(|index| target(&snapshot, self.tab, index, cx))
            .filter(|(_, reason)| reason.is_none())
            .map(|(target, _)| target)
            .collect()
    }

    pub(super) fn select_all(&mut self, cx: &mut Context<Self>) {
        let targets = self.selectable(cx);
        self.state.update(cx, |state, cx| {
            state.set_all_docker_selected(targets, true, cx)
        });
    }

    pub(super) fn render_table(
        &mut self,
        snapshot: &Snapshot,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        self.rows = sorted(snapshot, self.tab, self.sort[self.tab.index()]);
        let bar = TabBar::new("docker-tabs")
            .underline()
            .px(px(16.))
            .selected_index(self.tab.index())
            .on_click(cx.listener(|this, index: &usize, _, cx| {
                this.tab = Tab::ALL[*index];
                cx.notify();
            }))
            .children(Tab::ALL.map(|tab| {
                let label = format!("{} ({})", t(tab.label_key(), cx), tab.len(snapshot));
                TabItem::new().label(label)
            }));
        let muted = cx.theme().muted_foreground;
        let body = if self.rows.is_empty() {
            div()
                .p(px(16.))
                .text_color(muted)
                .child(t(&format!("{}-none", self.tab.label_key()), cx))
                .into_any_element()
        } else {
            uniform_list(
                "docker-rows",
                self.rows.len(),
                cx.processor(Self::render_rows),
            )
            .flex_1()
            .px(px(4.))
            .py(px(4.))
            .into_any_element()
        };
        card(cx)
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(240.))
            .child(bar)
            .child(self.render_header(cx))
            .child(body)
    }

    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let sort = self.sort[self.tab.index()];
        let selectable = self.selectable(cx);
        let docker = &self.state.read(cx).docker;
        let marked = selectable.iter().filter(|t| docker.is_selected(t)).count();
        let is_all = marked > 0 && marked == selectable.len();
        let theme = cx.theme();
        let foreground = theme.foreground;
        let secondary = theme.text_secondary();

        let check = (self.tab != Tab::BuildCache).then(|| {
            Checkbox::new("docker-all")
                .accessibility_label(t("docker-select-all", cx))
                .checked(is_all)
                .indeterminate(!is_all && marked > 0)
                .disabled(selectable.is_empty())
                .on_change(cx.listener(move |this, checked: &bool, _, cx| {
                    let (checked, targets) = (*checked, this.selectable(cx));
                    this.state.update(cx, |state, cx| {
                        state.set_all_docker_selected(targets, checked, cx)
                    });
                }))
        });
        let cells = columns(self.tab).map(|Column(key, width, column)| {
            let label = t(key, cx);
            let is_active = column == Some(sort.column);
            let text: SharedString = match (is_active, sort.descending) {
                (true, true) => format!("{label} ↓").into(),
                (true, false) => format!("{label} ↑").into(),
                _ => label,
            };
            let cell = sized(div().id(key), width, key == "col-size")
                .whitespace_nowrap()
                .when(is_active, |this| this.text_color(secondary))
                .child(text);
            match column {
                Some(column) => cell
                    .cursor_pointer()
                    .hover(|style| style.text_color(foreground))
                    .on_click(cx.listener(move |this, _, _, cx| this.sort_by(column, cx)))
                    .into_any_element(),
                None => cell.into_any_element(),
            }
        });
        row_layout()
            .h(px(32.))
            .mx(px(4.))
            .border_b_1()
            .border_color(theme.border)
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.muted_foreground)
            .map(|this| match check {
                Some(check) => this.child(check),
                None => this,
            })
            .children(cells)
    }

    fn render_rows(
        &mut self,
        range: Range<usize>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(snapshot) = self.snapshot(cx) else {
            return Vec::new();
        };
        let rows = self.rows.clone();
        range
            .filter_map(|position| {
                let index = *rows.get(position)?;
                (index < self.tab.len(&snapshot))
                    .then(|| self.render_row(&snapshot, position, index, cx))
            })
            .collect()
    }

    fn render_row(
        &self,
        snapshot: &Snapshot,
        position: usize,
        index: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let (muted, secondary, hover) = (
            theme.muted_foreground,
            theme.text_secondary(),
            theme.surface_hover(),
        );
        let check = target(snapshot, self.tab, index, cx).map(|(target, reason)| {
            let docker = &self.state.read(cx).docker;
            let is_busy = docker.removing.is_some();
            let checkbox = Checkbox::new(("docker-check", position))
                .checked(docker.is_selected(&target))
                .disabled(reason.is_some() || is_busy)
                .on_change(cx.listener(move |this, checked: &bool, _, cx| {
                    let (checked, target) = (*checked, target.clone());
                    this.state.update(cx, |state, cx| {
                        state.set_docker_selected(target, checked, cx)
                    });
                }));
            div()
                .id(("docker-check-hint", position))
                .flex_none()
                .when_some(reason, |this, reason| this.tooltip(tooltip(reason)))
                .child(checkbox)
        });
        let [name, second, size, date, status] = self.cells(snapshot, index, cx);
        let widths = columns(self.tab).map(|Column(_, width, _)| width);
        let date_hint = date.1.clone();
        row_layout()
            .id(("docker-row", position))
            .h(px(30.))
            .rounded(px(4.))
            .hover(move |style| style.bg(hover))
            .map(|this| match check {
                Some(check) => this.child(check),
                None => this,
            })
            .child(sized(div(), widths[0], false).truncate().child(name))
            .child(
                sized(div(), widths[1], false)
                    .truncate()
                    .text_color(secondary)
                    .child(second),
            )
            .child(
                sized(div(), widths[2], true)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(size),
            )
            .child(
                sized(div().id(("docker-date", position)), widths[3], false)
                    .text_color(muted)
                    .when_some(date_hint, |this, hint| this.tooltip(tooltip(hint)))
                    .child(date.0),
            )
            .child(sized(div(), widths[4], false).flex().child(status))
            .into_any_element()
    }
}

fn row_layout() -> Div {
    div()
        .w_full()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(12.))
        .px(px(12.))
        .text_size(px(12.))
}

/// Aplica el ancho de la columna; sin ancho ocupa lo que sobre.
fn sized<E: Styled>(element: E, width: Option<f32>, right: bool) -> E {
    let element = match width {
        Some(width) => element.flex_none().w(px(width)),
        None => element.flex_1().min_w_0(),
    };
    if right {
        element.text_right()
    } else {
        element
    }
}
