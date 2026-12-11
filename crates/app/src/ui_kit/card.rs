use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{div, px, AnyElement, App, Div, FontWeight, ParentElement, SharedString, Styled};

use crate::theme::DesignTokens as _;

/// Superficie con borde (`.card` del diseño).
pub fn card(cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .bg(theme.surface())
        .border_1()
        .border_color(theme.border)
        .rounded(px(6.))
        .overflow_hidden()
}

/// Cabecera de tarjeta, con un elemento opcional a la derecha.
pub fn card_header(title: SharedString, trailing: Option<AnyElement>, cx: &App) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(12.))
        .h(px(40.))
        .px(px(16.))
        .border_b_1()
        .border_color(cx.theme().border)
        .child(section_title(title, cx))
        .child(div().flex_1())
        .when_some(trailing, |this, trailing| this.child(trailing))
}

/// Título de sección (`.h-sec` del diseño).
pub fn section_title(title: SharedString, cx: &App) -> Div {
    div()
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().text_secondary())
        .child(title.to_uppercase())
}
