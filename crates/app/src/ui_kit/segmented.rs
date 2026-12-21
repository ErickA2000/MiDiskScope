use std::rc::Rc;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, App, ElementId, FontWeight, InteractiveElement as _, IntoElement, ParentElement,
    RenderOnce, SharedString, StatefulInteractiveElement as _, Styled, Window,
};

use crate::theme::DesignTokens as _;

type SelectHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// Selector de una opción entre pocas (`.seg` del diseño).
#[derive(IntoElement)]
pub struct Segmented {
    id: ElementId,
    label: SharedString,
    options: Vec<SharedString>,
    selected: Option<usize>,
    on_select: Option<SelectHandler>,
}

impl Segmented {
    pub fn new(
        id: impl Into<ElementId>,
        label: SharedString,
        options: impl IntoIterator<Item = SharedString>,
        selected: Option<usize>,
    ) -> Self {
        Self {
            id: id.into(),
            label,
            options: options.into_iter().collect(),
            selected,
            on_select: None,
        }
    }

    pub fn on_select(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Segmented {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (foreground, ring) = (theme.foreground, theme.ring);
        let options = self.options.into_iter().enumerate().map(|(index, option)| {
            let active = self.selected == Some(index);
            div()
                .id(index)
                .role(gpui_kit::Role::RadioButton)
                .aria_label(option.clone())
                .aria_toggled(active.into())
                .tab_index(0)
                .flex()
                .items_center()
                .h(px(26.))
                .px(px(12.))
                .rounded(px(4.))
                .border_1()
                .border_color(theme.transparent)
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.text_secondary())
                .cursor_pointer()
                .hover(|style| style.text_color(foreground))
                .focus_visible(|style| style.border_color(ring))
                .when(active, |this| {
                    this.bg(theme.accent_subtle())
                        .border_color(theme.progress_bar)
                        .text_color(foreground)
                })
                .when_some(self.on_select.clone(), |this, f| {
                    this.on_click(move |_, window, cx| f(index, window, cx))
                })
                .child(option)
        });

        div()
            .id(self.id)
            .role(gpui_kit::Role::RadioGroup)
            .aria_label(self.label)
            .flex()
            .flex_none()
            .p(px(2.))
            .gap(px(2.))
            .border_1()
            .border_color(theme.input)
            .rounded(px(6.))
            .bg(theme.background)
            .children(options)
    }
}
