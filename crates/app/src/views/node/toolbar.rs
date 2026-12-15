//! Barra sobre la lista de proyectos: dónde se busca, el progreso y el filtro por antigüedad.

use gpui_kit::component::button::Button;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, App, Context, Entity, InteractiveElement as _, IntoElement, ParentElement,
    PathPromptOptions, StatefulInteractiveElement as _, Styled, Window,
};

use super::{found_label, Age, NodeView};
use crate::format;
use crate::i18n::{t, tr};
use crate::state::AppState;
use crate::theme::DesignTokens as _;
use crate::ui_kit::chip;

impl NodeView {
    pub(super) fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let node = &state.node;
        let theme = cx.theme();
        let mono = theme.mono_font_family.clone();
        let root = format::path(&node.root, &state.home);
        let count = node.projects.len();
        let current = (node.search.as_ref()).map(|search| {
            search
                .current
                .as_ref()
                .map(|p| format::path(p, &state.home))
        });
        let field = div()
            .flex()
            .flex_none()
            .items_center()
            .w(px(140.))
            .h(px(28.))
            .px(px(8.))
            .border_1()
            .border_color(theme.border)
            .rounded(px(4.))
            .bg(theme.background)
            .font_family(mono.clone())
            .text_size(px(12.))
            .child(div().min_w_0().truncate().child(root));
        let separator = div()
            .flex_none()
            .w(px(1.))
            .h(px(20.))
            .mx(px(4.))
            .bg(theme.border);
        let progress = match current {
            Some(current) => div()
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap(px(8.))
                .child(Spinner::new().small())
                .child(
                    div()
                        .flex()
                        .min_w_0()
                        .gap(px(4.))
                        .text_size(px(12.))
                        .text_color(theme.text_secondary())
                        .child(div().flex_none().child(t("node-searching-in", cx)))
                        .when_some(current, |this, current| {
                            this.child(div().min_w_0().truncate().font_family(mono).child(current))
                        })
                        .child(
                            div()
                                .flex_none()
                                .child(format!("· {}", found_label(count, cx))),
                        ),
                )
                .child(
                    Button::new("cancel-node-search")
                        .small()
                        .label(t("action-cancel", cx))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.update(cx, |state, _| {
                                if let Some(search) = &state.node.search {
                                    search.cancel();
                                }
                            });
                        })),
                ),
            None => div()
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap(px(8.))
                .when(node.searched, |this| {
                    this.child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme.text_secondary())
                            .child(found_label(count, cx)),
                    )
                })
                .child(
                    Button::new("start-node-search")
                        .small()
                        .label(t("node-search", cx))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.update(cx, |state, cx| {
                                let root = state.node.root.clone();
                                state.search_node(root, cx);
                            });
                        })),
                ),
        };
        let chips = Age::ALL.map(|age| {
            chip(age.label_key(), t(age.label_key(), cx), age == self.age, cx)
                .on_click(cx.listener(move |this, _, _, cx| this.set_age(age, cx)))
        });
        let entity = self.state.clone();
        div()
            .flex()
            .flex_none()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .px(px(12.))
            .py(px(10.))
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .flex_none()
                    .text_size(px(12.))
                    .text_color(theme.text_secondary())
                    .child(t("node-search-in", cx)),
            )
            .child(field)
            .child(
                Button::new("change-node-root")
                    .small()
                    .label(t("node-change", cx))
                    .on_click(move |_, window, cx| choose_root(entity.clone(), window, cx)),
            )
            .child(separator)
            .child(progress)
            .child(
                div()
                    .id("node-age")
                    .flex()
                    .flex_none()
                    .gap(px(6.))
                    .role(gpui_kit::Role::Group)
                    .aria_label(t("node-age-filter", cx))
                    .children(chips),
            )
    }
}

/// Abre el selector de carpetas y busca en la elegida.
fn choose_root(state: Entity<AppState>, window: &mut Window, cx: &mut App) {
    let paths = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: None,
    });
    window
        .spawn(cx, async move |cx| {
            let error = match paths.await {
                Ok(Ok(paths)) => {
                    if let Some(path) = paths.and_then(|paths| paths.into_iter().next()) {
                        let _ = cx.update(|_, cx| {
                            state.update(cx, |state, cx| state.search_node(path, cx))
                        });
                    }
                    return;
                }
                Ok(Err(error)) => error.to_string(),
                Err(_) => return,
            };
            let _ = cx.update(|window, cx| {
                let text = tr("scan-picker-failed", [("error", error.into())], cx);
                window.push_notification(Notification::error(text), cx);
            });
        })
        .detach();
}
