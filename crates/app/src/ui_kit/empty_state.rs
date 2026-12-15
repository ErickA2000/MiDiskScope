use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, Icon};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, AnyElement, App, FontWeight, IntoElement, ParentElement, RenderOnce, SharedString,
    Styled, Window,
};

use crate::theme::DesignTokens as _;

/// Color del icono: acento por defecto; el resto, para estados que no son una invitación.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    Accent,
    Neutral,
    Warning,
    Error,
}

#[derive(IntoElement)]
pub struct EmptyState {
    icon: IconName,
    title: SharedString,
    text: SharedString,
    tone: Tone,
    actions: Vec<AnyElement>,
}

impl EmptyState {
    pub fn new(icon: IconName, title: SharedString, text: SharedString) -> Self {
        Self {
            icon,
            title,
            text,
            tone: Tone::Accent,
            actions: Vec::new(),
        }
    }

    pub fn error(self) -> Self {
        self.tone(Tone::Error)
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }
}

impl RenderOnce for EmptyState {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (icon_bg, icon_color) = match self.tone {
            Tone::Accent => (theme.accent_subtle(), theme.accent_text()),
            Tone::Neutral => (theme.track(), theme.text_secondary()),
            Tone::Warning => (theme.warning.opacity(0.12), theme.warning),
            Tone::Error => (theme.error_text().opacity(0.12), theme.error_text()),
        };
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
                    .bg(icon_bg)
                    .text_color(icon_color)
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
            .when(!self.actions.is_empty(), |this| {
                this.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .justify_center()
                        .gap(px(8.))
                        .mt(px(6.))
                        .children(self.actions),
                )
            })
    }
}
