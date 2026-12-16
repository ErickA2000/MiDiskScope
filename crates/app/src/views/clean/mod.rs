//! Vista Limpieza (DISENO.md §4.3).

mod result;
mod rules;

pub(super) use rules::rule_name;

use std::collections::HashSet;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, AnyElement, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement, Render, SharedString, StatefulInteractiveElement as _, Styled, Subscription,
    Window,
};

use super::confirm_clean::confirm_clean;
use super::export::export_button;
use super::scan_controls::centered;
use super::View;
use crate::format;
use crate::i18n::{t, tr};
use crate::state::AppState;
use crate::ui_kit::{view_layout, EmptyState};

pub struct CleanView {
    state: Entity<AppState>,
    /// Reglas con el detalle desplegado.
    expanded: HashSet<String>,
    _observe: Subscription,
}

impl CleanView {
    pub fn new(state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        let observe = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            expanded: HashSet::new(),
            _observe: observe,
        }
    }

    fn toggle_expanded(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.expanded.remove(id) {
            self.expanded.insert(id.to_owned());
        }
        cx.notify();
    }

    fn clean_selected(&self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let selected = state.clean.selected();
        if state.can_clean() && !selected.is_empty() {
            confirm_clean(self.state.clone(), selected, window, cx);
        }
    }

    fn subtitle(&self, cx: &Context<Self>) -> Option<SharedString> {
        let clean = &self.state.read(cx).clean;
        if clean.analyzing.is_some() {
            return Some(t("clean-analyzing", cx));
        }
        let date = format::date_time(clean.analyzed_at?, cx).to_string();
        let count = clean.analysis.as_ref()?.len();
        let size = format::size(clean.total_size()?, cx);
        let args = [
            ("date", date.into()),
            ("n", count.into()),
            ("size", size.into()),
        ];
        Some(tr("clean-summary", args, cx))
    }

    fn render_total(&self, size: u64, cx: &Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_none()
            .flex_col()
            .items_end()
            .mr(px(8.))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(cx.theme().muted_foreground)
                    .child(t("clean-selected", cx)),
            )
            .child(
                div()
                    .text_size(px(20.))
                    .line_height(px(26.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(format::size(size, cx)),
            )
    }

    fn render_empty(&self, is_analyzing: bool, cx: &Context<Self>) -> AnyElement {
        if is_analyzing {
            let loading = div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(Spinner::new().small())
                .child(t("clean-analyzing", cx));
            return centered(loading).into_any_element();
        }
        centered(EmptyState::new(
            View::Clean.icon(),
            t("clean-empty-title", cx),
            t("clean-empty", cx),
        ))
        .into_any_element()
    }
}

impl Render for CleanView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let selected: u64 = state.clean.selected().iter().map(|a| a.size()).sum();
        let is_none_selected = state.clean.selected().is_empty();
        let is_analyzing = state.clean.analyzing.is_some();
        let is_cleaning = state.clean.running.is_some();
        let can_clean = state.can_clean();
        let is_empty = state.clean.analysis.as_ref().is_none_or(Vec::is_empty);

        let content = if is_empty {
            self.render_empty(is_analyzing, cx)
        } else {
            self.render_rules(cx).into_any_element()
        };
        let result = self.render_result(cx);

        view_layout(t(View::Clean.title_key(), cx), cx)
            .subtitle(self.subtitle(cx))
            .action(self.render_total(selected, cx))
            .action(export_button(
                "export-clean",
                &self.state,
                AppState::clean_export,
                cx,
            ))
            .action(
                Button::new("analyze")
                    .small()
                    .icon(IconName::RefreshCw)
                    .label(t("action-analyze", cx))
                    .disabled(is_analyzing || is_cleaning)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.state.update(cx, |state, cx| state.analyze(cx));
                    })),
            )
            .action(
                Button::new("clean-selected")
                    .small()
                    .primary()
                    .icon(IconName::Sparkles)
                    .label(t("action-clean", cx))
                    .disabled(!can_clean || is_none_selected)
                    .when(!can_clean, |this| this.tooltip(t("explore-busy", cx)))
                    .on_click(cx.listener(|this, _, window, cx| this.clean_selected(window, cx))),
            )
            .child(
                div()
                    .id("clean")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .gap(px(16.))
                    .p(px(24.))
                    .pb(px(16.))
                    .overflow_y_scroll()
                    .children(result)
                    .child(content),
            )
    }
}

#[cfg(test)]
mod tests;
