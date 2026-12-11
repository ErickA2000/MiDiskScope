//! Confirmación de la limpieza de temporales (DISENO.md §6.1).

use std::sync::Arc;

use gpui_kit::component::button::Button;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, AnyElement, App, AppContext as _, Context, Entity, FocusHandle, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement, Render, StatefulInteractiveElement as _,
    Styled, Subscription, Window,
};
use midiskscope_cleaner::{preview_rules, CleanPlan, DeleteMode, Risk, RuleAnalysis};

use super::clean::rule_name;
use super::confirm_delete::{confirm_item, danger_button, open_confirm, MAX_VISIBLE};
use crate::format;
use crate::i18n::{t, tr};
use crate::state::AppState;
use crate::theme::DesignTokens as _;
use crate::ui_kit::{admin_badge, risk_badge};

/// Pide confirmación para limpiar `rules`. El foco empieza en «Cancelar».
pub fn confirm_clean(
    state: Entity<AppState>,
    rules: Vec<Arc<RuleAnalysis>>,
    window: &mut Window,
    cx: &mut App,
) {
    let cancel_focus = cx.focus_handle();
    let view = cx.new(|cx| ConfirmClean::new(state, rules, cancel_focus.clone(), window, cx));
    open_confirm(view, &cancel_focus, window, cx);
}

struct ConfirmClean {
    state: Entity<AppState>,
    rules: Vec<Arc<RuleAnalysis>>,
    plan: CleanPlan,
    mode: DeleteMode,
    /// Palabra que hay que escribir si alguna regla es de riesgo alto.
    word: Entity<InputState>,
    cancel_focus: FocusHandle,
    _subscription: Subscription,
}

impl ConfirmClean {
    fn new(
        state: Entity<AppState>,
        rules: Vec<Arc<RuleAnalysis>>,
        cancel_focus: FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let word = cx.new(|cx| InputState::new(window, cx));
        let subscription = cx.subscribe(&word, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let mut this = Self {
            state,
            rules,
            plan: CleanPlan::default(),
            mode: DeleteMode::ToTrash,
            word,
            cancel_focus,
            _subscription: subscription,
        };
        this.set_mode(DeleteMode::ToTrash, cx);
        this
    }

    fn set_mode(&mut self, mode: DeleteMode, cx: &mut Context<Self>) {
        self.mode = mode;
        self.plan = preview_rules(&self.rules, mode, self.state.read(cx).protected());
        cx.notify();
    }

    /// Reglas que se van a ejecutar con el modo elegido.
    fn active(&self) -> impl Iterator<Item = &Arc<RuleAnalysis>> {
        let is_permanent = self.mode == DeleteMode::Permanent;
        let allowed = move |a: &&Arc<RuleAnalysis>| is_permanent || !a.rule.is_permanent_only();
        self.rules.iter().filter(allowed)
    }

    fn admin_rules(&self) -> impl Iterator<Item = &Arc<RuleAnalysis>> {
        self.active().filter(|a| a.rule.admin.is_some())
    }

    fn total(&self) -> u64 {
        self.plan.total_size() + self.admin_rules().map(|a| a.size()).sum::<u64>()
    }

    fn needs_word(&self) -> bool {
        self.active().any(|a| a.rule.risk == Risk::High)
    }

    fn can_confirm(&self, cx: &App) -> bool {
        let word_ok = || self.word.read(cx).value() == t("confirm-word", cx);
        self.active().next().is_some() && (!self.needs_word() || word_ok())
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_confirm(cx) {
            return;
        }
        let (rules, mode) = (self.rules.clone(), self.mode);
        window.close_dialog(cx);
        self.state
            .update(cx, |state, cx| state.clean(rules, mode, cx));
    }

    fn render_items(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let theme = cx.theme();
        let home = &self.state.read(cx).home;
        let mut rows: Vec<_> = self
            .admin_rules()
            .map(|analysis| {
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(12.))
                    .h(px(30.))
                    .px(px(12.))
                    .border_b_1()
                    .border_color(theme.border)
                    .text_size(px(12.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(rule_name(&analysis.rule.id, cx)),
                    )
                    .child(admin_badge(cx))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format::size(analysis.size(), cx)),
                    )
                    .into_any_element()
            })
            .collect();
        // Primero lo excluido, que si no podría quedar oculto, y después lo más grande.
        let excluded = self.plan.excluded.iter().map(|item| (item, true));
        let mut items: Vec<_> = self.plan.items.iter().collect();
        items.sort_by_key(|item| std::cmp::Reverse(item.size));
        let items = excluded.chain(items.into_iter().map(|item| (item, false)));
        rows.extend(
            items
                .take(MAX_VISIBLE)
                .map(|(item, excluded)| confirm_item(item, excluded, home, cx).into_any_element()),
        );
        rows
    }

    fn render_word(&self, cx: &Context<Self>) -> impl IntoElement {
        let label = tr(
            "confirm-type",
            [("word", t("confirm-word", cx).to_string().into())],
            cx,
        );
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .mt(px(16.))
            .child(label.clone())
            .child(Input::new(&self.word).aria_label(label))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(cx.theme().muted_foreground)
                    .child(t("confirm-type-hint", cx)),
            )
    }
}

impl Render for ConfirmClean {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_permanent = self.mode == DeleteMode::Permanent;
        let needs_word = self.needs_word();
        let can_confirm = self.can_confirm(cx);
        let postponed = self.rules.len() - self.active().count();
        let count = self.plan.items.len() + self.admin_rules().count();
        let (title, text, total, confirm) = if is_permanent {
            (
                "confirm-delete-title",
                "confirm-delete-text",
                "confirm-total-delete",
                "confirm-do-delete",
            )
        } else {
            (
                "confirm-trash-title",
                "confirm-trash-text",
                "confirm-total-trash",
                "confirm-do-trash",
            )
        };
        let rows = self.render_items(cx);
        let hidden = (self.plan.items.len() + self.plan.excluded.len()).saturating_sub(MAX_VISIBLE);
        let theme = cx.theme();

        div()
            .flex()
            .flex_col()
            .text_size(px(13.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(20.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr(title, [("n", count.into())], cx)),
                    )
                    .when(needs_word, |this| this.child(risk_badge(Risk::High, cx))),
            )
            .child(
                div()
                    .mt(px(6.))
                    .text_color(theme.text_secondary())
                    .child(t(text, cx)),
            )
            .child(
                div()
                    .id("confirm-items")
                    .mt(px(16.))
                    .max_h(px(248.))
                    .overflow_y_scroll()
                    .border_1()
                    .border_color(theme.border)
                    .rounded(px(6.))
                    .bg(theme.background)
                    .children(rows)
                    .when(hidden > 0, |this| {
                        this.child(div().p(px(8.)).text_size(px(12.)).child(tr(
                            "confirm-more",
                            [("n", hidden.into())],
                            cx,
                        )))
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .mt(px(12.))
                    .text_color(theme.text_secondary())
                    .child(div().flex_1().child(t(total, cx)))
                    .child(
                        div()
                            .text_size(px(20.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.foreground)
                            .child(format::size(self.total(), cx)),
                    ),
            )
            .child(
                div().mt(px(14.)).child(
                    Checkbox::new("permanent")
                        .label(t("confirm-permanent", cx))
                        .checked(is_permanent)
                        .on_change(cx.listener(|this, checked: &bool, _, cx| {
                            let mode = if *checked {
                                DeleteMode::Permanent
                            } else {
                                DeleteMode::ToTrash
                            };
                            this.set_mode(mode, cx);
                        })),
                ),
            )
            .when(postponed > 0, |this| {
                this.child(
                    div()
                        .mt(px(6.))
                        .text_size(px(12.))
                        .text_color(theme.warning)
                        .child(tr("confirm-postponed", [("n", postponed.into())], cx)),
                )
            })
            .when(needs_word, |this| this.child(self.render_word(cx)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .mt(px(20.))
                    .pt(px(14.))
                    .border_t_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(12.))
                            .text_color(theme.muted_foreground)
                            .child(t("confirm-keys", cx)),
                    )
                    .child(
                        Button::new("cancel-delete")
                            .label(t("action-cancel", cx))
                            .track_focus(&self.cancel_focus)
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        danger_button(t(confirm, cx), cx)
                            .disabled(!can_confirm)
                            .on_click(cx.listener(|this, _, window, cx| this.confirm(window, cx))),
                    ),
            )
    }
}

#[cfg(test)]
mod tests;
