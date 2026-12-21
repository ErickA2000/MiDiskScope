//! Diálogo de confirmación de borrado (DISENO.md §6.1).

use std::path::Path;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme as _, Icon, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, App, AppContext as _, Context, Entity, FocusHandle, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement, Render, SharedString,
    StatefulInteractiveElement as _, Styled, Window,
};
use midiskscope_cleaner::{CleanItem, CleanPlan, DeleteMode};

use crate::format;
use crate::i18n::{t, tr};
use crate::settings::{DeletePreference, Settings};
use crate::state::AppState;

pub(super) const MAX_VISIBLE: usize = 200;

/// Pide confirmación. El foco empieza en «Cancelar» e Intro nunca confirma.
pub fn confirm_delete(state: Entity<AppState>, plan: CleanPlan, window: &mut Window, cx: &mut App) {
    let cancel_focus = cx.focus_handle();
    let view = cx.new(|cx| ConfirmDelete::new(state, plan, cancel_focus.clone(), cx));
    open_confirm(view, &cancel_focus, window, cx);
}

/// Abre un diálogo que solo se confirma con su botón: ni Intro ni pulsar fuera.
pub(super) fn open_confirm<V: Render>(
    view: Entity<V>,
    cancel_focus: &FocusHandle,
    window: &mut Window,
    cx: &mut App,
) {
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(580.))
            .close_button(false)
            .overlay_closable(false)
            .on_ok(|_, _, _| false)
            .child(view.clone())
    });
    cancel_focus.focus(window, cx);
}

struct ConfirmDelete {
    state: Entity<AppState>,
    plan: CleanPlan,
    permanent: bool,
    cancel_focus: FocusHandle,
}

impl ConfirmDelete {
    /// Empieza en «permanente» solo si el ajuste `delete_mode` lo dice.
    fn new(state: Entity<AppState>, plan: CleanPlan, cancel_focus: FocusHandle, cx: &App) -> Self {
        Self {
            state,
            plan,
            permanent: Settings::get(cx).delete_mode == DeletePreference::Permanent,
            cancel_focus,
        }
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mode = if self.permanent {
            DeleteMode::Permanent
        } else {
            DeleteMode::ToTrash
        };
        let plan = self.plan.clone();
        window.close_dialog(cx);
        self.state
            .update(cx, |state, cx| state.delete(plan, mode, cx));
    }
}

impl Render for ConfirmDelete {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.plan.items.len();
        let (title, text, total, confirm) = if self.permanent {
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
        let home = &self.state.read(cx).home;
        let items = self.plan.items.iter().map(|item| (item, false));
        let excluded = self.plan.excluded.iter().map(|item| (item, true));
        let rows: Vec<_> = items
            .chain(excluded)
            .take(MAX_VISIBLE)
            .map(|(item, excluded)| confirm_item(item, excluded, home, cx).into_any_element())
            .collect();
        let hidden = (count + self.plan.excluded.len()).saturating_sub(MAX_VISIBLE);
        let theme = cx.theme();
        div()
            .flex()
            .flex_col()
            .text_size(px(13.))
            .child(
                div()
                    .text_size(px(20.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr(title, [("n", count.into())], cx)),
            )
            .child(
                div()
                    .mt(px(6.))
                    .text_color(theme.sidebar_foreground)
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
                    .text_color(theme.sidebar_foreground)
                    .child(div().flex_1().child(t(total, cx)))
                    .child(
                        div()
                            .text_size(px(20.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.foreground)
                            .child(format::size(self.plan.total_size(), cx)),
                    ),
            )
            .child(
                div().mt(px(14.)).child(
                    Checkbox::new("permanent")
                        .label(t("confirm-permanent", cx))
                        .checked(self.permanent)
                        .on_change(cx.listener(|this, checked: &bool, _, cx| {
                            this.permanent = *checked;
                            cx.notify();
                        })),
                ),
            )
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
                    .when(count > 0, |this| {
                        this.child(danger_button(t(confirm, cx), cx).on_click(cx.listener(
                            |this, _, window, cx| {
                                this.confirm(window, cx);
                            },
                        )))
                    }),
            )
    }
}

/// Fila de la lista: lo que se borrará o, tachado, lo que se excluye.
pub(super) fn confirm_item(
    item: &CleanItem,
    excluded: bool,
    home: &Path,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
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
                .when(excluded, |this| {
                    this.line_through().text_color(theme.muted_foreground)
                })
                .child(format::path(&item.path, home)),
        )
        .map(|this| {
            if excluded {
                this.child(Icon::new(IconName::Lock).size(px(12.)))
                    .text_color(theme.muted_foreground)
                    .child(t("confirm-excluded", cx))
            } else {
                this.child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format::size(item.size, cx)),
                )
            }
        })
}

/// Campo en el que hay que escribir la palabra de confirmación (riesgo alto, DISENO.md §6.1).
pub(super) fn word_field(word: &Entity<InputState>, cx: &App) -> impl IntoElement {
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
        .child(Input::new(word).aria_label(label))
        .child(
            div()
                .text_size(px(12.))
                .text_color(cx.theme().muted_foreground)
                .child(t("confirm-type-hint", cx)),
        )
}

pub(super) fn word_typed(word: &Entity<InputState>, cx: &App) -> bool {
    word.read(cx).value() == t("confirm-word", cx)
}

/// Botón rojo que confirma el borrado.
pub(super) fn danger_button(label: SharedString, cx: &App) -> Button {
    let theme = cx.theme();
    // Las variantes `danger` y `custom` de gpui-component rebajan el fondo al 20 %; el
    // diseño lo pide sólido, así que además se fija `bg`.
    let danger = ButtonCustomVariant::new(cx)
        .color(theme.danger)
        .foreground(theme.danger_foreground)
        .hover(theme.danger_hover)
        .active(theme.danger_active);
    Button::new("confirm-delete")
        .custom(danger)
        .bg(theme.danger)
        .icon(IconName::Trash)
        .label(label)
}

#[cfg(test)]
mod tests;
