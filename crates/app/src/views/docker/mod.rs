//! Vista Docker (DISENO.md §4.5).

mod cells;
mod states;
mod table;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, App, Context, Entity, FocusHandle, Focusable, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement, Render, SharedString, StatefulInteractiveElement as _, Styled,
    Subscription, Window,
};
use midiskscope_docker::{DockerPlan, QuickClean, Snapshot, Usage};

use super::confirm_docker::confirm_docker;
use super::{tooltip, View};
use crate::actions::{DeleteSelected, SelectAll, DOCKER_CONTEXT};
use crate::format;
use crate::i18n::{t, tr};
use crate::state::AppState;
use crate::theme::DesignTokens as _;
use crate::ui_kit::{card, section_title, view_layout};

use table::Sort;
pub use table::Tab;

pub struct DockerView {
    state: Entity<AppState>,
    focus_handle: FocusHandle,
    pub(crate) tab: Tab,
    sort: [Sort; Tab::ALL.len()],
    /// Índices de la pestaña actual, ya ordenados; se calculan al pintar.
    rows: Vec<usize>,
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

    fn subtitle(&self, cx: &Context<Self>) -> Option<SharedString> {
        let docker = &self.state.read(cx).docker;
        if docker.loading.is_some() {
            return Some(t("docker-loading", cx));
        }
        let date = format::date_time(docker.loaded_at?, cx).to_string();
        let total = docker.snapshot.as_ref()?.totals.reclaimable();
        let args = [
            ("date", date.into()),
            ("size", format::size(total, cx).into()),
        ];
        Some(tr("docker-summary", args, cx))
    }

    fn render_quick_clean(&self, is_disabled: bool, cx: &Context<Self>) -> impl IntoElement {
        let state = self.state.clone();
        Button::new("quick-clean")
            .small()
            .icon(IconName::ChevronDown)
            .label(t("docker-quick-clean", cx))
            .disabled(is_disabled)
            .dropdown_menu(move |mut menu, _, cx| {
                let Some(snapshot) = state.read(cx).docker.snapshot.clone() else {
                    return menu;
                };
                for clean in QuickClean::ALL {
                    let plan = DockerPlan::quick(&snapshot, clean);
                    let label = format!(
                        "{} · {}",
                        t(quick_clean_key(clean), cx),
                        format::size(plan.total_size(), cx)
                    );
                    let mut item = PopupMenuItem::new(label).disabled(plan.is_empty());
                    if clean == QuickClean::UnusedVolumes {
                        item = item.icon(IconName::TriangleAlert);
                    }
                    let state = state.clone();
                    menu = menu.item(item.on_click(move |_, window, cx| {
                        confirm_docker(state.clone(), plan.clone(), window, cx);
                    }));
                }
                menu
            })
    }

    fn render_cards(&self, snapshot: &Snapshot, cx: &Context<Self>) -> impl IntoElement {
        let totals = snapshot.totals;
        let cards = [
            ("docker-images", totals.images, Some("docker-shared-hint")),
            ("docker-containers", totals.containers, None),
            ("docker-volumes", totals.volumes, None),
            ("docker-build-cache", totals.build_cache, None),
        ]
        .map(|(key, usage, hint)| stat_card(key, usage, hint, cx));
        div().grid().grid_cols(4).gap(px(16.)).children(cards)
    }
}

pub fn quick_clean_key(clean: QuickClean) -> &'static str {
    match clean {
        QuickClean::DanglingImages => "docker-quick-dangling",
        QuickClean::UnusedImages => "docker-quick-unused-images",
        QuickClean::StoppedContainers => "docker-quick-stopped",
        QuickClean::BuildCache => "docker-quick-build-cache",
        QuickClean::UnusedVolumes => "docker-quick-volumes",
    }
}

/// Tarjeta con el tamaño de un tipo y lo que se puede recuperar.
fn stat_card(key: &'static str, usage: Usage, hint: Option<&str>, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let reclaimable = tr(
        "docker-reclaimable",
        [
            ("size", format::size(usage.reclaimable, cx).into()),
            ("n", usage.count.into()),
        ],
        cx,
    );
    card(cx)
        .flex()
        .flex_col()
        .gap(px(4.))
        .p(px(14.))
        .min_w_0()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(section_title(t(key, cx), cx))
                .when_some(hint, |this, hint| {
                    this.child(
                        div()
                            .id(key)
                            .tooltip(tooltip(t(hint, cx)))
                            .text_color(theme.muted_foreground)
                            .child(Icon::new(IconName::Info).size(px(14.))),
                    )
                }),
        )
        .child(
            div()
                .text_size(px(20.))
                .line_height(px(26.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(format::size(usage.size, cx)),
        )
        .child(
            div()
                .truncate()
                .text_size(px(12.))
                .text_color(theme.text_secondary())
                .child(reclaimable),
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
        let selected = docker.selected();
        let snapshot = docker.snapshot.clone();
        let is_available = docker.is_available();
        let title = t(View::Docker.title_key(), cx);

        let Some(snapshot) = snapshot.filter(|_| is_available) else {
            let layout = view_layout(title, cx).child(self.render_state(cx));
            return self.wrap(layout, cx);
        };

        let delete_label = if selected.is_empty() {
            t("docker-delete", cx)
        } else {
            tr(
                "docker-delete-n",
                [
                    ("n", selected.removals.len().into()),
                    ("size", format::size(selected.total_size(), cx).into()),
                ],
                cx,
            )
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
            .action(self.render_quick_clean(!can_remove, cx))
            .action(
                Button::new("delete-docker")
                    .small()
                    .primary()
                    .icon(IconName::Trash)
                    .label(delete_label)
                    .disabled(!can_remove || selected.is_empty())
                    .on_click(cx.listener(|this, _, window, cx| this.delete_selected(window, cx))),
            )
            .child(content);
        self.wrap(layout, cx)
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
            .size_full()
            .child(content)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests;
