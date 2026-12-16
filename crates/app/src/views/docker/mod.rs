//! Vista Docker (DISENO.md §4.5).

mod cells;
mod footer;
mod keyboard;
mod quick_clean;
mod states;
mod table;
mod vdisk;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, App, Context, Entity, FocusHandle, Focusable, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, ParentElement, Render, SharedString, Styled,
    Subscription, Window,
};
use midiskscope_docker::Snapshot;

use super::confirm_docker::confirm_docker;
use super::View;
use crate::actions::{
    DeleteSelected, SelectAll, SelectNext, SelectPrevious, ToggleRow, DOCKER_CONTEXT,
};
use crate::format;
use crate::i18n::{t, tr};
use crate::state::AppState;
use crate::theme::DesignTokens as _;
use crate::ui_kit::{card, view_layout};

use table::Sort;
pub use table::Tab;

pub struct DockerView {
    state: Entity<AppState>,
    focus_handle: FocusHandle,
    pub(crate) tab: Tab,
    sort: [Sort; Tab::ALL.len()],
    /// Índices de la pestaña actual, ya ordenados; se calculan al pintar.
    rows: Vec<usize>,
    /// Fila activa de la tabla (posición en `rows`), para el teclado.
    pub(crate) cursor: Option<usize>,
    _observe: Subscription,
}

impl DockerView {
    pub fn new(state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        let observe = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            focus_handle: cx.focus_handle(),
            tab: Tab::Images,
            sort: [Sort::default(); Tab::ALL.len()],
            rows: Vec::new(),
            cursor: None,
            _observe: observe,
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_handle.focus(window, cx);
    }

    fn snapshot(&self, cx: &App) -> Option<std::sync::Arc<Snapshot>> {
        self.state.read(cx).docker.snapshot.clone()
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| state.load_docker(cx));
    }

    pub(crate) fn delete_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        if !state.can_remove_docker() {
            return;
        }
        let plan = state.docker.selected();
        confirm_docker(self.state.clone(), plan, window, cx);
    }

    /// «Docker 27.4.1 · /var/run/docker.sock · total 20,9 GiB» (o «Podman 5.2.0 · …»).
    pub(crate) fn subtitle(&self, cx: &App) -> Option<SharedString> {
        let docker = &self.state.read(cx).docker;
        if docker.loading.is_some() {
            return Some(t("docker-loading", cx));
        }
        let snapshot = docker.snapshot.as_ref()?;
        let daemon = &snapshot.daemon;
        let size = format::size(snapshot.totals.size(), cx);
        let (host, size) = (daemon.host.clone().into(), size.into());
        let engine = daemon.engine_name().into();
        Some(match &daemon.version {
            Some(version) => tr(
                "docker-subtitle",
                [
                    ("engine", engine),
                    ("version", version.clone().into()),
                    ("host", host),
                    ("size", size),
                ],
                cx,
            ),
            None => tr(
                "docker-subtitle-no-version",
                [("engine", engine), ("host", host), ("size", size)],
                cx,
            ),
        })
    }

    fn render_cards(&self, snapshot: &Snapshot, cx: &Context<Self>) -> impl IntoElement {
        let totals = snapshot.totals;
        let accent = cx.theme().accent_text();
        let secondary = cx.theme().text_secondary();
        let reclaimable = |size| {
            tr(
                "docker-reclaimable",
                [("size", format::size(size, cx).into())],
                cx,
            )
        };
        let idle = |usage: midiskscope_docker::Usage| usage.count.saturating_sub(usage.active);
        let cards = [
            (
                "docker-images",
                totals.images.size,
                reclaimable(totals.images.reclaimable),
                accent,
            ),
            (
                "docker-containers",
                totals.containers.size,
                tr(
                    "docker-containers-count",
                    [
                        ("n", totals.containers.count.into()),
                        ("stopped", idle(totals.containers).into()),
                    ],
                    cx,
                ),
                secondary,
            ),
            (
                "docker-volumes",
                totals.volumes.size,
                tr(
                    "docker-volumes-count",
                    [
                        ("n", totals.volumes.count.into()),
                        ("unused", idle(totals.volumes).into()),
                    ],
                    cx,
                ),
                secondary,
            ),
            (
                "docker-build-cache",
                totals.build_cache.size,
                reclaimable(totals.build_cache.reclaimable),
                accent,
            ),
        ]
        .map(|(key, size, detail, color)| stat_card(t(key, cx), size, detail, color, cx));
        div()
            .grid()
            .grid_cols(4)
            .gap(px(16.))
            .flex_none()
            .children(cards)
    }
}

/// Tarjeta con lo que ocupa un tipo y un detalle debajo.
fn stat_card(
    label: SharedString,
    size: u64,
    detail: SharedString,
    color: Hsla,
    cx: &App,
) -> impl IntoElement {
    card(cx)
        .flex()
        .flex_col()
        .gap(px(4.))
        .px(px(16.))
        .py(px(12.))
        .min_w_0()
        .child(
            div()
                .text_size(px(12.))
                .text_color(cx.theme().muted_foreground)
                .child(label),
        )
        .child(
            div()
                .text_size(px(20.))
                .line_height(px(26.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(format::size(size, cx)),
        )
        .child(
            div()
                .truncate()
                .text_size(px(12.))
                .text_color(color)
                .child(detail),
        )
}

impl Focusable for DockerView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for DockerView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let docker = &state.docker;
        let is_loading = docker.loading.is_some();
        let can_remove = state.can_remove_docker();
        let snapshot = docker.snapshot.clone();
        let is_available = docker.is_available();
        let title = t(View::Docker.title_key(), cx);

        let disks = vdisk::vdisk_button(&docker.virtual_disks, cx);
        let Some(snapshot) = snapshot.filter(|_| is_available) else {
            let mut layout = view_layout(title, cx);
            if let Some(button) = disks {
                layout = layout.action(button);
            }
            let layout = layout.child(self.render_state(cx));
            return self.wrap(layout, cx);
        };

        let content = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap(px(16.))
            .p(px(24.))
            .pb(px(16.))
            .when_some(self.state.read(cx).docker.error.clone(), |this, error| {
                this.child(states::error_banner(error, cx))
            })
            .child(self.render_cards(&snapshot, cx))
            .child(self.render_table(&snapshot, cx));

        let layout = view_layout(title, cx)
            .subtitle(self.subtitle(cx))
            .action(
                Button::new("reload-docker")
                    .small()
                    .icon(IconName::RefreshCw)
                    .label(t("action-reload", cx))
                    .disabled(is_loading || !can_remove)
                    .on_click(cx.listener(|this, _, _, cx| this.reload(cx))),
            )
            .action(self.render_quick_clean(!can_remove, cx));
        let layout = match disks {
            Some(button) => layout.action(button),
            None => layout,
        };
        self.wrap(layout.child(content), cx)
    }
}

impl DockerView {
    /// Contexto de los atajos y foco de la vista. Tiene que estar en todos los estados: si el
    /// elemento enfocado no se pinta, los atajos globales dejan de llegar.
    fn wrap(&self, content: impl IntoElement, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        div()
            .id("docker")
            .key_context(DOCKER_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(
                cx.listener(|this, _: &DeleteSelected, window, cx| {
                    this.delete_selected(window, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &SelectAll, _, cx| this.select_all(cx)))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.move_cursor(-1, cx)))
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.move_cursor(1, cx)))
            .on_action(cx.listener(|this, _: &ToggleRow, _, cx| this.toggle_cursor(cx)))
            .size_full()
            .child(content)
            .into_any_element()
    }
}

#[cfg(test)]
mod design_tests;
#[cfg(test)]
mod tests;

#[cfg(test)]
mod keyboard_tests;
