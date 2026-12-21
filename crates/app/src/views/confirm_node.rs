//! Confirmación de la limpieza de la caché de npm o del store de pnpm (DISENO.md §6.1).

use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _};
use gpui_kit::{
    div, px, App, AppContext as _, Context, Entity, FocusHandle, FontWeight, IntoElement,
    ParentElement, Render, Styled, Window,
};
use midiskscope_node::ToolKind;

use super::confirm_delete::{danger_button, open_confirm};
use crate::format;
use crate::i18n::t;
use crate::state::AppState;

/// Pide confirmación. El foco empieza en «Cancelar» e Intro nunca confirma.
pub fn confirm_node_cache(
    state: Entity<AppState>,
    kind: ToolKind,
    window: &mut Window,
    cx: &mut App,
) {
    if !state.read(cx).can_clean_node_cache() {
        return;
    }
    let cancel_focus = cx.focus_handle();
    let view = cx.new(|_| ConfirmNodeCache {
        state,
        kind,
        cancel_focus: cancel_focus.clone(),
    });
    open_confirm(view, &cancel_focus, window, cx);
}

/// Claves de título, texto y botón de cada herramienta.
pub fn cache_keys(kind: ToolKind) -> [&'static str; 3] {
    match kind {
        ToolKind::Npm => [
            "node-confirm-npm-title",
            "node-confirm-npm-text",
            "node-clean-npm",
        ],
        ToolKind::Pnpm => [
            "node-confirm-pnpm-title",
            "node-confirm-pnpm-text",
            "node-prune-pnpm",
        ],
    }
}

struct ConfirmNodeCache {
    state: Entity<AppState>,
    kind: ToolKind,
    cancel_focus: FocusHandle,
}

impl ConfirmNodeCache {
    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let kind = self.kind;
        window.close_dialog(cx);
        self.state
            .update(cx, |state, cx| state.clean_node_cache(kind, cx));
    }
}

impl Render for ConfirmNodeCache {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let [title, text, confirm] = cache_keys(self.kind);
        let node = &self.state.read(cx).node;
        let cache = (node.tools.as_ref()).and_then(|tools| tools.get(self.kind)?.cache.clone());
        let home = self.state.read(cx).home.clone();
        let theme = cx.theme();
        let mono = theme.mono_font_family.clone();
        let line = |label: gpui_kit::SharedString, value: String, is_mono: bool| {
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .h(px(30.))
                .px(px(12.))
                .text_size(px(12.))
                .child(
                    div()
                        .flex_none()
                        .w(px(120.))
                        .text_color(theme.muted_foreground)
                        .child(label),
                )
                .child({
                    let value = div().flex_1().min_w_0().truncate().child(value);
                    if is_mono {
                        value.font_family(mono.clone())
                    } else {
                        value
                    }
                })
        };
        let mut details = vec![line(
            t("node-confirm-command", cx),
            self.kind.clean_command().to_owned(),
            true,
        )];
        if let Some(cache) = &cache {
            details.push(line(
                t("node-confirm-folder", cx),
                format::path(&cache.path, &home),
                true,
            ));
        }
        div()
            .flex()
            .flex_col()
            .text_size(px(13.))
            .child(
                div()
                    .text_size(px(20.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t(title, cx)),
            )
            .child(
                div()
                    .mt(px(6.))
                    .text_color(theme.sidebar_foreground)
                    .child(t(text, cx)),
            )
            .child(
                div()
                    .mt(px(16.))
                    .border_1()
                    .border_color(theme.border)
                    .rounded(px(6.))
                    .bg(theme.background)
                    .children(details),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .mt(px(12.))
                    .text_color(theme.sidebar_foreground)
                    .child(div().flex_1().child(t("node-confirm-size", cx)))
                    .child(
                        div()
                            .text_size(px(20.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.foreground)
                            .child(format::size(cache.map_or(0, |c| c.size), cx)),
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
                        Button::new("cancel-node-cache")
                            .label(t("action-cancel", cx))
                            .track_focus(&self.cancel_focus)
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(danger_button(t(confirm, cx), cx).on_click(cx.listener(
                        |this, _, window, cx| {
                            this.confirm(window, cx);
                        },
                    ))),
            )
    }
}
