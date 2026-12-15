//! Confirmación de un borrado en Docker (DISENO.md §4.5 y §6.1).
//!
//! Docker no tiene papelera: no hay casilla de borrado permanente porque siempre lo es. Si el
//! plan incluye volúmenes, hay que escribir la palabra de confirmación.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, AnyElement, App, AppContext as _, Context, Entity, FocusHandle, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement, Render, SharedString,
    StatefulInteractiveElement as _, Styled, Subscription, Window,
};
use midiskscope_cleaner::Risk;
use midiskscope_docker::{DockerPlan, Removal, Target};

use super::confirm_delete::{danger_button, open_confirm, word_field, word_typed, MAX_VISIBLE};
use crate::format;
use crate::i18n::{t, tr};
use crate::state::AppState;
use crate::theme::DesignTokens as _;
use crate::ui_kit::risk_badge;

/// Pide confirmación para `plan`. El foco empieza en «Cancelar» e Intro nunca confirma.
pub fn confirm_docker(
    state: Entity<AppState>,
    plan: DockerPlan,
    window: &mut Window,
    cx: &mut App,
) {
    if plan.is_empty() {
        return;
    }
    let cancel_focus = cx.focus_handle();
    let view = cx.new(|cx| ConfirmDocker::new(state, plan, cancel_focus.clone(), window, cx));
    open_confirm(view, &cancel_focus, window, cx);
}

/// Tipo común de todo el plan («images», «containers» o «volumes»), para los textos.
pub fn plan_kind(plan: &DockerPlan) -> Option<&'static str> {
    let kind = |removal: &Removal| match removal.target {
        Target::Image { .. } => Some("images"),
        Target::Container { .. } => Some("containers"),
        Target::Volume { .. } => Some("volumes"),
        Target::BuildCache => None,
    };
    let mut kinds = plan.removals.iter().map(kind);
    let first = kinds.next()??;
    kinds.all(|other| other == Some(first)).then_some(first)
}

/// `base` o, si todo el plan es de un tipo, `base-<tipo>`.
fn key_for(base: &str, plan: &DockerPlan) -> String {
    match plan_kind(plan) {
        Some(kind) => format!("{base}-{kind}"),
        None => base.to_owned(),
    }
}

/// Nombre de lo que se va a borrar, para listas y avisos.
pub fn removal_label(removal: &Removal, cx: &App) -> SharedString {
    match &removal.target {
        Target::Image { id, tags } => {
            let id = id.strip_prefix("sha256:").unwrap_or(id);
            let short = id.get(..12).unwrap_or(id);
            match tags.first() {
                Some(tag) => format!("{tag} · {short}").into(),
                None => format!("<none>:<none> · {short}").into(),
            }
        }
        Target::Container { name, .. } => {
            tr("docker-item-container", [("name", name.clone().into())], cx)
        }
        Target::Volume { name } => tr("docker-item-volume", [("name", name.clone().into())], cx),
        Target::BuildCache => t("docker-item-build-cache", cx),
    }
}

pub(crate) struct ConfirmDocker {
    state: Entity<AppState>,
    plan: DockerPlan,
    word: Entity<InputState>,
    cancel_focus: FocusHandle,
    _subscription: Subscription,
}

impl ConfirmDocker {
    fn new(
        state: Entity<AppState>,
        plan: DockerPlan,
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
        Self {
            state,
            plan,
            word,
            cancel_focus,
            _subscription: subscription,
        }
    }

    pub(crate) fn can_confirm(&self, cx: &App) -> bool {
        !self.plan.is_empty() && (!self.plan.is_high_risk() || word_typed(&self.word, cx))
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_confirm(cx) {
            return;
        }
        let plan = self.plan.clone();
        window.close_dialog(cx);
        self.state
            .update(cx, |state, cx| state.remove_docker(plan, cx));
    }

    fn render_items(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let theme = cx.theme();
        self.plan
            .removals
            .iter()
            .take(MAX_VISIBLE)
            .map(|removal| {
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
                            .font_family(theme.mono_font_family.clone())
                            .child(removal_label(removal, cx)),
                    )
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format::size(removal.size, cx)),
                    )
                    .into_any_element()
            })
            .collect()
    }
}

impl Render for ConfirmDocker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.plan.removals.len();
        let is_high_risk = self.plan.is_high_risk();
        let can_confirm = self.can_confirm(cx);
        let hidden = count.saturating_sub(MAX_VISIBLE);
        let rows = self.render_items(cx);
        let theme = cx.theme();

        let danger = theme.error_text();
        let icon = if is_high_risk {
            IconName::TriangleAlert
        } else {
            IconName::Trash
        };
        let text = if is_high_risk {
            "docker-confirm-volumes"
        } else {
            "docker-confirm-text"
        };
        let title = tr(
            &key_for("docker-confirm-title", &self.plan),
            [("n", count.into())],
            cx,
        );
        div()
            .flex()
            .flex_col()
            .text_size(px(13.))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(14.))
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(px(36.))
                            .rounded(px(8.))
                            .bg(danger.opacity(0.12))
                            .text_color(danger)
                            .child(Icon::new(icon).size(px(20.))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .gap(px(6.))
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .text_size(px(20.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(title),
                                    )
                                    .when(is_high_risk, |this| {
                                        this.child(risk_badge(Risk::High, cx))
                                    }),
                            )
                            .child(div().text_color(theme.text_secondary()).child(t(text, cx))),
                    ),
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
                    .child(div().flex_1().child(t("docker-confirm-total", cx)))
                    .child(
                        div()
                            .text_size(px(20.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.foreground)
                            .child(format::size(self.plan.total_size(), cx)),
                    ),
            )
            .when(is_high_risk, |this| this.child(word_field(&self.word, cx)))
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
                        danger_button(t(&key_for("docker-confirm-do", &self.plan), cx), cx)
                            .disabled(!can_confirm)
                            .on_click(cx.listener(|this, _, window, cx| this.confirm(window, cx))),
                    ),
            )
    }
}

#[cfg(test)]
mod tests;
