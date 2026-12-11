use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, Icon};
use gpui_kit::{
    div, px, App, FontWeight, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window,
};

use crate::theme::DesignTokens as _;

#[derive(IntoElement)]
pub struct EmptyState {
    icon: IconName,
    title: SharedString,
    text: SharedString,
}

impl EmptyState {
    pub fn new(icon: IconName, title: SharedString, text: SharedString) -> Self {
        Self { icon, title, text }
    }
}

impl RenderOnce for EmptyState {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(10.))
            .p(px(24.))
            .text_center()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(48.))
                    .rounded(px(10.))
                    .bg(theme.accent_subtle())
                    .text_color(theme.accent_text())
                    .child(Icon::new(self.icon).size(px(20.))),
            )
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.title),
            )
            .child(
                div()
                    .max_w(px(320.))
                    .text_color(theme.text_secondary())
                    .child(self.text),
            )
    }
}
