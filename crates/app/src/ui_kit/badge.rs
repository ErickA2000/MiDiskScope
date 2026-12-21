use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, Icon};
use gpui_kit::{div, px, App, Div, FontWeight, Hsla, ParentElement, SharedString, Styled};
use midiskscope_cleaner::Risk;

use crate::i18n::t;
use crate::theme::DesignTokens as _;

/// Etiqueta corta sobre un fondo del mismo color (`.badge` del diseño).
pub fn badge(text: SharedString, color: Hsla) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(5.))
        .h(px(20.))
        .max_w_full()
        .px(px(8.))
        .rounded_full()
        .bg(color.opacity(0.12))
        .text_color(color)
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .child(div().min_w_0().truncate().child(text))
}

/// Riesgo de una limpieza. Lleva texto: el color no es la única señal.
pub fn risk_badge(risk: Risk, cx: &App) -> Div {
    let theme = cx.theme();
    let (key, color) = match risk {
        Risk::Low => ("risk-low", theme.success),
        Risk::Medium => ("risk-medium", theme.warning),
        Risk::High => ("risk-high", theme.error_text()),
    };
    with_icon(
        badge(t(key, cx), color),
        div().size(px(6.)).rounded_full().bg(color),
    )
}

/// La limpieza pide permisos de administrador.
pub fn admin_badge(cx: &App) -> Div {
    with_icon(
        badge(t("clean-admin", cx), cx.theme().text_secondary()),
        Icon::new(IconName::Shield).size(px(12.)),
    )
}

/// Aviso de una condición que falta por cumplir.
pub fn warning_badge(text: SharedString, cx: &App) -> Div {
    with_icon(
        badge(text, cx.theme().warning),
        Icon::new(IconName::TriangleAlert).size(px(12.)),
    )
}

/// En `badge` el icono va delante del texto.
fn with_icon(badge: Div, icon: impl gpui_kit::IntoElement) -> Div {
    badge.flex_row_reverse().child(icon)
}

/// Tecla de un atajo (`.k` del diseño).
pub fn kbd(key: SharedString, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .flex_none()
        .px(px(5.))
        .border_1()
        .border_color(theme.window_border)
        .rounded(px(4.))
        .font_family(theme.mono_font_family.clone())
        .font_weight(FontWeight::NORMAL)
        .text_size(px(11.))
        .line_height(px(16.))
        .text_color(theme.muted_foreground)
        .child(key)
}
