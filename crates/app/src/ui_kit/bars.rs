use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{
    div, px, relative, App, Hsla, IntoElement, ParentElement, Pixels, RenderOnce, Styled, Window,
};

use crate::theme::DesignTokens as _;

/// Barra horizontal de proporción, de 0 a 1.
#[derive(IntoElement)]
pub struct UsageBar {
    fraction: f32,
    color: Hsla,
    height: Pixels,
}

impl UsageBar {
    pub fn new(fraction: f32, color: Hsla) -> Self {
        Self {
            fraction: fraction.clamp(0., 1.),
            color,
            height: px(6.),
        }
    }

    pub fn height(mut self, height: Pixels) -> Self {
        self.height = height;
        self
    }
}

impl RenderOnce for UsageBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .w_full()
            .h(self.height)
            .rounded_full()
            .overflow_hidden()
            .bg(cx.theme().track())
            .child(
                div()
                    .h_full()
                    .w(relative(self.fraction))
                    .rounded_full()
                    .bg(self.color),
            )
    }
}

/// Barra apilada: cada tramo es (proporción, color).
#[derive(IntoElement)]
pub struct StackedBar(pub Vec<(f32, Hsla)>);

impl RenderOnce for StackedBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .flex()
            .w_full()
            .h(px(16.))
            .gap(px(1.))
            .rounded(px(4.))
            .overflow_hidden()
            .bg(cx.theme().track())
            .children(
                self.0
                    .into_iter()
                    .map(|(fraction, color)| div().h_full().w(relative(fraction)).bg(color)),
            )
    }
}

/// Color de una unidad según lo llena que está: menos del 75 %, hasta el 90 % o más.
pub fn usage_color(percent: f32, cx: &App) -> Hsla {
    let theme = cx.theme();
    if percent > 90. {
        theme.error_text()
    } else if percent >= 75. {
        theme.warning
    } else {
        theme.success
    }
}

/// Cuadrado de color de una leyenda.
pub fn swatch(color: Hsla) -> impl IntoElement {
    div().flex_none().size(px(8.)).rounded(px(2.)).bg(color)
}
