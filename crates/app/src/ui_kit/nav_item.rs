use gpui_kit::assets::IconName;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Icon};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, App, ClickEvent, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement, RenderOnce, SharedString, StatefulInteractiveElement as _, Styled, Window,
};

use crate::theme::DesignTokens as _;

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Fila de la barra lateral; plegada muestra solo el icono y un tooltip.
#[derive(IntoElement)]
pub struct NavItem {
    id: ElementId,
    icon: IconName,
    label: SharedString,
    shortcut: &'static str,
    active: bool,
    collapsed: bool,
    badge: Option<SharedString>,
    on_click: Option<ClickHandler>,
}

impl NavItem {
    pub fn new(
        id: impl Into<ElementId>,
        icon: IconName,
        label: SharedString,
        shortcut: &'static str,
    ) -> Self {
        Self {
            id: id.into(),
            icon,
            label,
            shortcut,
            active: false,
            collapsed: false,
            badge: None,
            on_click: None,
        }
    }

    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }

    /// Insignia gris tras el nombre, como «No disponible» (DISENO.md §3).
    pub fn badge(mut self, badge: Option<SharedString>) -> Self {
        self.badge = badge;
        self
    }

    /// Texto de la insignia, para comprobarlo en los tests de la barra lateral.
    #[cfg(test)]
    pub(crate) fn badge_text(&self) -> Option<&SharedString> {
        self.badge.as_ref()
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }
}

impl RenderOnce for NavItem {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (hover_bg, foreground, ring) = (theme.surface_hover(), theme.foreground, theme.ring);
        let tooltip = SharedString::from(format!("{} ({})", self.label, self.shortcut));

        div()
            .id(self.id)
            .role(gpui_kit::Role::Button)
            .aria_label(self.label.clone())
            .tab_index(0)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .h(px(36.))
            .rounded(px(6.))
            .border_1()
            .border_color(theme.transparent)
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.text_secondary())
            .cursor_pointer()
            .focus_visible(|style| style.border_color(ring))
            .map(|this| {
                if self.active {
                    this.bg(theme.accent_subtle()).text_color(foreground).child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .h_full()
                            .w(px(2.))
                            .rounded_l(px(6.))
                            .bg(theme.accent_text()),
                    )
                } else {
                    this.hover(|style| style.bg(hover_bg).text_color(foreground))
                }
            })
            .when_some(self.on_click, |this, f| this.on_click(f))
            .child(
                Icon::new(self.icon)
                    .size(px(16.))
                    .when(self.active, |icon| icon.text_color(theme.accent_text())),
            )
            .map(|this| {
                if self.collapsed {
                    this.w(px(40.))
                        .justify_center()
                        .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
                } else {
                    this.w_full()
                        .px(px(10.))
                        .child(div().flex_1().truncate().child(self.label))
                        .when_some(self.badge, |this, text| {
                            this.child(crate::ui_kit::badge(text, theme.muted_foreground))
                        })
                        .child(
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
                                .child(self.shortcut),
                        )
                }
            })
    }
}
