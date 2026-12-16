//! Componentes propios reutilizables (DISENO.md §5).

mod badge;
mod bars;
mod card;
mod controls;
mod empty_state;
mod nav_item;
mod segmented;

pub use badge::{admin_badge, badge, kbd, risk_badge, warning_badge};
pub use bars::{swatch, usage_color, StackedBar, UsageBar};
pub use card::{card, card_header, section_title};
pub use controls::{chip, command_box, delete_button, info_note};
pub use empty_state::{EmptyState, Tone};
pub use nav_item::NavItem;
pub use segmented::Segmented;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, AnyElement, App, Div, FontWeight, IntoElement, ParentElement, SharedString, Styled,
};

/// Contenido de una vista bajo su encabezado. Lo que se añada va al área de contenido.
pub fn view_layout(title: SharedString, cx: &App) -> ViewLayout {
    let theme = cx.theme();
    ViewLayout {
        header: div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .h(px(64.))
            .px(px(24.))
            .border_b_1()
            .border_color(theme.border),
        title,
        title_note: None,
        subtitle: None,
        muted: theme.muted_foreground,
        actions: Vec::new(),
        content: div().flex().flex_col().flex_1().min_h_0(),
    }
}

pub struct ViewLayout {
    header: Div,
    title: SharedString,
    /// Texto secundario junto al título, como «(npm / pnpm)».
    title_note: Option<SharedString>,
    subtitle: Option<SharedString>,
    muted: gpui_kit::Hsla,
    actions: Vec<AnyElement>,
    content: Div,
}

impl ViewLayout {
    pub fn title_note(mut self, note: SharedString) -> Self {
        self.title_note = Some(note);
        self
    }

    pub fn subtitle(mut self, subtitle: Option<SharedString>) -> Self {
        self.subtitle = subtitle;
        self
    }

    /// Elemento a la derecha del encabezado.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }
}

impl Styled for ViewLayout {
    fn style(&mut self) -> &mut gpui_kit::StyleRefinement {
        self.content.style()
    }
}

impl ParentElement for ViewLayout {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.content.extend(elements);
    }
}

impl IntoElement for ViewLayout {
    type Element = Div;

    fn into_element(self) -> Div {
        let heading = div()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .flex()
                    .gap(px(6.))
                    .text_size(px(20.))
                    .line_height(px(26.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.title)
                    .when_some(self.title_note, |this, note| {
                        this.child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(self.muted)
                                .child(note),
                        )
                    }),
            )
            .when_some(self.subtitle, |this, subtitle| {
                this.child(
                    div()
                        .truncate()
                        .text_size(px(12.))
                        .text_color(self.muted)
                        .child(subtitle),
                )
            });
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(self.header.child(heading).children(self.actions))
            .child(self.content)
    }
}
