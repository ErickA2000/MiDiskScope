//! Lista de reglas de limpieza.

use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement,
    Pixels, SharedString, StatefulInteractiveElement as _, Styled,
};
use midiskscope_cleaner::{Risk, RuleAnalysis};

use super::CleanView;
use crate::format;
use crate::i18n::{t, tr};
use crate::theme::DesignTokens as _;
use crate::ui_kit::{admin_badge, card, risk_badge, warning_badge};
use crate::views::tooltip;

const SIZE_WIDTH: Pixels = px(84.);
const FILES_WIDTH: Pixels = px(104.);
const RISK_WIDTH: Pixels = px(92.);
const NEEDS_WIDTH: Pixels = px(200.);
const EXPAND_WIDTH: Pixels = px(28.);

pub fn rule_name(id: &str, cx: &gpui_kit::App) -> SharedString {
    t(&format!("rule-{id}"), cx)
}

impl CleanView {
    pub(super) fn render_rules(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let analysis = self.state.read(cx).clean.analysis.clone();
        let rows: Vec<_> = analysis
            .iter()
            .flatten()
            .enumerate()
            .map(|(index, rule)| self.render_rule(index, rule, cx))
            .collect();
        card(cx)
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(260.))
            .child(self.render_header(cx))
            .child(
                div()
                    .id("rules")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(rows),
            )
            .child(self.render_footer(cx))
    }

    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let clean = &self.state.read(cx).clean;
        let selected = clean.selected().len();
        // «Todas» son las que marca la casilla: las de riesgo alto van aparte.
        let is_all = clean
            .analysis
            .iter()
            .flatten()
            .filter(|a| a.is_selectable() && a.rule.risk != Risk::High)
            .all(|a| clean.is_selected(a));
        let is_all = is_all && selected > 0;
        let is_disabled = clean.running.is_some();
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .h(px(36.))
            .px(px(16.))
            .border_b_1()
            .border_color(cx.theme().border)
            .text_size(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(cx.theme().muted_foreground)
            .child(
                Checkbox::new("all-rules")
                    .accessibility_label(t("clean-select-all", cx))
                    .checked(is_all)
                    .indeterminate(!is_all && selected > 0)
                    .disabled(is_disabled)
                    .on_change(cx.listener(|this, checked: &bool, _, cx| {
                        let checked = *checked;
                        this.state
                            .update(cx, |state, cx| state.set_all_rules_selected(checked, cx));
                    })),
            )
            .child(div().w(EXPAND_WIDTH))
            .child(div().flex_1().child(t("clean-rule", cx)))
            .child(div().w(SIZE_WIDTH).text_right().child(t("col-size", cx)))
            .child(div().w(FILES_WIDTH).text_right().child(t("col-files", cx)))
            .child(div().w(RISK_WIDTH).child(t("clean-risk", cx)))
            .child(div().w(NEEDS_WIDTH).child(t("clean-needs", cx)))
    }

    fn render_rule(
        &self,
        index: usize,
        analysis: &Arc<RuleAnalysis>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let clean = &self.state.read(cx).clean;
        let id = analysis.rule.id.clone();
        let name = rule_name(&id, cx);
        let is_expanded = self.expanded.contains(&id);
        let is_blocked = analysis.open_app.is_some();
        let is_selected = clean.is_selected(analysis);
        let is_disabled = clean.running.is_some() || !analysis.is_selectable();
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let secondary = theme.text_secondary();
        let unknown = analysis.is_unknown && analysis.units.is_empty();
        let size: SharedString = if unknown {
            "—".into()
        } else {
            format::size(analysis.size(), cx).into()
        };
        let files: SharedString = if unknown {
            "—".into()
        } else {
            format::number(analysis.files(), cx).into()
        };

        let checkbox = {
            let id = id.clone();
            Checkbox::new(("rule", index))
                .accessibility_label(name.clone())
                .checked(is_selected)
                .disabled(is_disabled)
                .on_change(cx.listener(move |this, checked: &bool, _, cx| {
                    let checked = *checked;
                    this.state
                        .update(cx, |state, cx| state.set_rule_selected(&id, checked, cx));
                }))
        };
        let expand = {
            let id = id.clone();
            let (icon, key) = if is_expanded {
                (IconName::ChevronDown, "clean-collapse")
            } else {
                (IconName::ChevronRight, "clean-expand")
            };
            Button::new(("expand", index))
                .ghost()
                .small()
                .w(EXPAND_WIDTH)
                .icon(icon)
                .tooltip(t(key, cx))
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_expanded(&id, cx)))
        };
        let needs = div()
            .id(("needs", index))
            .flex()
            .gap(px(6.))
            .w(NEEDS_WIDTH)
            .when(analysis.rule.admin.is_some(), |this| {
                this.tooltip(tooltip(t("clean-admin-hint", cx)))
                    .child(admin_badge(cx))
            })
            .when_some(analysis.open_app.clone(), |this, app| {
                let text = tr("clean-close-app", [("app", app.into())], cx);
                this.child(warning_badge(text, cx))
            });
        let row = div()
            .flex()
            .items_center()
            .gap(px(12.))
            .h(px(50.))
            .px(px(16.))
            .when(is_blocked, |this| this.text_color(muted))
            .child(checkbox)
            .child(expand)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().font_weight(FontWeight::MEDIUM).child(name))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.))
                            .text_color(muted)
                            .child(t(&format!("rule-{id}-desc"), cx)),
                    ),
            )
            .child(
                div()
                    .id(("size", index))
                    .w(SIZE_WIDTH)
                    .text_right()
                    .font_weight(FontWeight::SEMIBOLD)
                    .tooltip(tooltip(format::exact_size(analysis.size(), cx)))
                    .child(size),
            )
            .child(
                div()
                    .w(FILES_WIDTH)
                    .text_right()
                    .text_size(px(12.))
                    .when(!is_blocked, |this| this.text_color(secondary))
                    .child(files),
            )
            .child(
                div()
                    .flex()
                    .w(RISK_WIDTH)
                    .child(risk_badge(analysis.rule.risk, cx)),
            )
            .child(needs);
        div()
            .border_b_1()
            .border_color(theme.border)
            .child(row)
            .when(is_expanded, |this| {
                this.child(self.render_groups(analysis, cx))
            })
            .into_any_element()
    }

    /// Carpetas en las que se encontró algo, bajo la regla desplegada.
    fn render_groups(&self, analysis: &RuleAnalysis, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let home = &self.state.read(cx).home;
        let groups = analysis.groups.iter().map(|group| {
            let files = format::number(group.files, cx);
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .h(px(26.))
                .pl(px(12.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_family(theme.mono_font_family.clone())
                        .text_color(theme.text_secondary())
                        .child(format::path(&group.path, home)),
                )
                .child(
                    div()
                        .w(SIZE_WIDTH)
                        .text_right()
                        .child(format::size(group.size, cx)),
                )
                .child(
                    div()
                        .w(FILES_WIDTH)
                        .text_right()
                        .text_color(theme.muted_foreground)
                        .child(tr("extension-files", [("n", files.into())], cx)),
                )
                .child(div().w(RISK_WIDTH + NEEDS_WIDTH + px(12.)))
        });
        div()
            .ml(px(96.))
            .mr(px(16.))
            .mb(px(12.))
            .py(px(4.))
            .border_l_1()
            .border_color(theme.window_border)
            .text_size(px(12.))
            .children(groups)
    }

    fn render_footer(&self, cx: &Context<Self>) -> impl IntoElement {
        let clean = &self.state.read(cx).clean;
        let selected = clean.selected();
        let size = selected.iter().map(|analysis| analysis.size()).sum();
        let total = clean.analysis.as_ref().map_or(0, Vec::len);
        let count = tr(
            "clean-count",
            [("n", selected.len().into()), ("total", total.into())],
            cx,
        );
        let theme = cx.theme();
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .h(px(44.))
            .px(px(16.))
            .border_t_1()
            .border_color(theme.border)
            .bg(theme.background)
            .text_size(px(12.))
            .text_color(theme.text_secondary())
            .child(
                Icon::new(IconName::Info)
                    .size(px(16.))
                    .text_color(theme.muted_foreground),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(t("clean-note", cx)),
            )
            .child(div().flex_none().child(count))
            .child(div().flex_none().child("·"))
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.foreground)
                    .child(format::size(size, cx)),
            )
    }
}
