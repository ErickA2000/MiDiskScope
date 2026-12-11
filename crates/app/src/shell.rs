//! Ventana principal: barra de título, barra lateral, vista activa y barra de estado (DISENO.md §3).

use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, Icon, TitleBar};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, img, px, AnyView, Context, FocusHandle, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement, Render, StatefulInteractiveElement as _, Styled, Subscription, Window,
};

use crate::actions::*;
use crate::i18n::t;
use crate::theme::{DesignTokens as _, ThemePreference};
use crate::ui_kit::NavItem;
use crate::views::View;

pub struct Shell {
    focus_handle: FocusHandle,
    active: View,
    collapsed: bool,
    views: [(View, AnyView); View::ALL.len()],
    _appearance: Subscription,
}

impl Shell {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        ThemePreference::current(cx).apply(window, cx);
        let appearance = cx.observe_window_appearance(window, |_, window, cx| {
            ThemePreference::current(cx).apply(window, cx);
        });

        // Los atajos solo llegan si el foco está dentro de la ventana.
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);

        Self {
            focus_handle,
            active: View::Summary,
            collapsed: false,
            views: View::ALL.map(|view| (view, view.build(cx))),
            _appearance: appearance,
        }
    }

    fn go_to(&mut self, view: View, cx: &mut Context<Self>) {
        self.active = view;
        cx.notify();
    }

    fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.collapsed = !self.collapsed;
        cx.notify();
    }

    fn nav_item(&self, view: View, cx: &mut Context<Self>) -> NavItem {
        NavItem::new(
            view.title_key(),
            view.icon(),
            t(view.title_key(), cx),
            view.shortcut(),
        )
        .active(view == self.active)
        .collapsed(self.collapsed)
        .on_click(cx.listener(move |this, _, _, cx| this.go_to(view, cx)))
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let items = View::ALL
            .into_iter()
            .filter(|view| *view != View::Settings)
            .map(|view| self.nav_item(view, cx))
            .collect::<Vec<_>>();
        let settings = self.nav_item(View::Settings, cx);
        let toggle_key = if self.collapsed {
            "sidebar-expand"
        } else {
            "sidebar-collapse"
        };
        let toggle = NavItem::new(
            "toggle-sidebar",
            IconName::PanelLeft,
            t(toggle_key, cx),
            "Ctrl+B",
        )
        .collapsed(self.collapsed)
        .on_click(cx.listener(|this, _, _, cx| this.toggle_sidebar(cx)));
        let theme = cx.theme();

        div()
            .id("sidebar")
            .role(gpui_kit::Role::Navigation)
            .aria_label(t("sidebar-label", cx))
            .flex()
            .flex_col()
            .flex_none()
            .w(px(if self.collapsed { 56. } else { 220. }))
            .h_full()
            .gap(px(2.))
            .px(px(8.))
            .py(px(12.))
            .when(self.collapsed, |this| this.items_center())
            .border_r_1()
            .border_color(theme.sidebar_border)
            .bg(theme.sidebar)
            .children(items)
            .child(
                div()
                    .flex_none()
                    .h(px(1.))
                    .w_full()
                    .my(px(8.))
                    .bg(theme.sidebar_border),
            )
            .child(settings)
            .child(div().flex_1())
            .child(toggle)
    }

    fn render_title_bar(&self) -> impl IntoElement {
        TitleBar::new().h(px(36.)).child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(img(crate::assets::LOGO).size(px(20.)))
                .child("MiDiskScope"),
        )
    }

    fn render_status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .h(px(28.))
            .px(px(12.))
            .border_t_1()
            .border_color(theme.status_bar_border)
            .bg(theme.status_bar)
            .text_size(px(12.))
            .text_color(theme.text_secondary())
            .child(
                Icon::new(IconName::Check)
                    .size(px(14.))
                    .text_color(theme.muted_foreground),
            )
            .child(t("status-idle", cx))
            .child(div().flex_1())
            .child(
                div().flex().gap(px(4.)).child(t("status-freed", cx)).child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.success)
                        .child("0 B"),
                ),
            )
            .child(div().text_color(theme.muted_foreground).child("·"))
            .child(
                div()
                    .text_color(theme.muted_foreground)
                    .child(concat!("v", env!("CARGO_PKG_VERSION"))),
            )
    }
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = self
            .views
            .iter()
            .find(|(view, _)| *view == self.active)
            .map(|(_, entity)| entity.clone());

        div()
            .id("shell")
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &GoToSummary, _, cx| this.go_to(View::Summary, cx)))
            .on_action(cx.listener(|this, _: &GoToExplore, _, cx| this.go_to(View::Explore, cx)))
            .on_action(cx.listener(|this, _: &GoToClean, _, cx| this.go_to(View::Clean, cx)))
            .on_action(cx.listener(|this, _: &GoToApps, _, cx| this.go_to(View::Apps, cx)))
            .on_action(cx.listener(|this, _: &GoToDocker, _, cx| this.go_to(View::Docker, cx)))
            .on_action(cx.listener(|this, _: &GoToNode, _, cx| this.go_to(View::Node, cx)))
            .on_action(cx.listener(|this, _: &GoToSettings, _, cx| this.go_to(View::Settings, cx)))
            .on_action(cx.listener(|this, _: &ToggleSidebar, _, cx| this.toggle_sidebar(cx)))
            .flex()
            .flex_col()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .text_size(px(13.))
            .child(self.render_title_bar())
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.render_sidebar(cx))
                    .child(div().flex_1().min_w_0().h_full().children(view)),
            )
            .child(self.render_status_bar(cx))
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::component::Theme;
    use gpui_kit::{px, rgb, Entity, Hsla, TestAppContext, VisualTestContext};

    use super::*;

    fn open(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
        cx.update(crate::init);
        let (shell, cx) = cx.add_window_view(Shell::new);
        cx.simulate_resize(gpui_kit::size(px(960.), px(600.)));
        (shell, cx)
    }

    #[gpui_kit::test]
    fn shortcuts_navigate_to_every_view(cx: &mut TestAppContext) {
        let (shell, cx) = open(cx);
        assert_eq!(shell.read_with(cx, |s, _| s.active), View::Summary);
        for (keys, view) in [
            ("ctrl-2", View::Explore),
            ("ctrl-3", View::Clean),
            ("ctrl-4", View::Apps),
            ("ctrl-5", View::Docker),
            ("ctrl-6", View::Node),
            ("ctrl-,", View::Settings),
            ("ctrl-1", View::Summary),
        ] {
            cx.simulate_keystrokes(keys);
            assert_eq!(shell.read_with(cx, |s, _| s.active), view, "{keys}");
        }
    }

    #[gpui_kit::test]
    fn ctrl_b_toggles_the_sidebar(cx: &mut TestAppContext) {
        let (shell, cx) = open(cx);
        cx.simulate_keystrokes("ctrl-b");
        assert!(shell.read_with(cx, |s, _| s.collapsed));
        cx.simulate_keystrokes("ctrl-b");
        assert!(!shell.read_with(cx, |s, _| s.collapsed));
    }

    #[gpui_kit::test]
    fn theme_preference_changes_the_colors(cx: &mut TestAppContext) {
        let (_, cx) = open(cx);
        for (preference, background) in [
            (ThemePreference::Dark, 0x0D0A14),
            (ThemePreference::Light, 0xFAF8FD),
        ] {
            cx.update(|window, cx| preference.set(window, cx));
            let actual = cx.update(|_, cx| Theme::global(cx).background);
            assert_eq!(actual, Hsla::from(rgb(background)));
        }
    }
}
