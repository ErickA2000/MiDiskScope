//! Componentes propios reutilizables (DISENO.md §5).

mod empty_state;
mod nav_item;
mod segmented;

pub use empty_state::EmptyState;
pub use nav_item::NavItem;
pub use segmented::Segmented;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{div, px, App, Div, FontWeight, IntoElement, ParentElement, SharedString, Styled};

/// Contenido de una vista bajo su encabezado. Lo que se añada va al área de contenido.
pub fn view_layout(title: SharedString, cx: &App) -> ViewLayout {
    ViewLayout {
        header: div()
            .flex()
            .flex_none()
            .items_center()
            .h(px(64.))
            .px(px(24.))
            .border_b_1()
            .border_color(cx.theme().border)
            .text_size(px(20.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(title),
        content: div().flex().flex_col().flex_1().min_h_0(),
    }
}

pub struct ViewLayout {
    header: Div,
    content: Div,
}

impl Styled for ViewLayout {
    fn style(&mut self) -> &mut gpui_kit::StyleRefinement {
        self.content.style()
    }
}

impl ParentElement for ViewLayout {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.content.extend(elements);
    }
}

impl IntoElement for ViewLayout {
    type Element = Div;

    fn into_element(self) -> Div {
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(self.header)
            .child(self.content)
    }
}
