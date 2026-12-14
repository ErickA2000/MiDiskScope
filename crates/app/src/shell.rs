//! Ventana principal: barra de título, barra lateral, vista activa y barra de estado (DISENO.md §3).

use gpui_kit::assets::IconName;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{ActiveTheme as _, TitleBar, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, img, px, AnyView, AppContext as _, Context, Entity, FocusHandle, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement, Render, StatefulInteractiveElement as _,
    Styled, Subscription, Window,
};
use midiskscope_cleaner::{CleanReport, DeleteMode, FailureReason};
use midiskscope_docker::{Availability, DockerReport};

use crate::actions::*;
use crate::format;
use crate::i18n::{t, tr};
use crate::state::{AppState, StateEvent};
use crate::status_bar::StatusBar;
use crate::theme::ThemePreference;
use crate::ui_kit::NavItem;
use crate::views::{
    removal_label, CleanView, DockerView, ExploreView, PendingView, SettingsView, SummaryView, View,
};

pub struct Shell {
    focus_handle: FocusHandle,
    active: View,
    collapsed: bool,
    state: Entity<AppState>,
    explore: Entity<ExploreView>,
    docker: Entity<DockerView>,
    /// La que muestra la barra lateral, para repintar solo cuando cambia.
    docker_availability: Option<Availability>,
    views: [(View, AnyView); View::ALL.len()],
    status_bar: Entity<StatusBar>,
    _subscriptions: [Subscription; 3],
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

        let state = cx.new(AppState::new);
        let events = cx.subscribe_in(&state, window, |this, _, event, window, cx| {
            this.handle_event(event, window, cx);
        });
        let observe = cx.observe(&state, |this: &mut Self, state, cx| {
            let availability = state.read(cx).docker.availability;
            if availability != this.docker_availability {
                this.docker_availability = availability;
                cx.notify();
            }
        });
        let explore = cx.new(|cx| ExploreView::new(state.clone(), window, cx));
        let docker = cx.new(|cx| DockerView::new(state.clone(), cx));
        let views = View::ALL.map(|view| {
            let entity: AnyView = match view {
                View::Summary => cx.new(|cx| SummaryView::new(state.clone(), cx)).into(),
                View::Explore => explore.clone().into(),
                View::Clean => cx.new(|cx| CleanView::new(state.clone(), cx)).into(),
                View::Docker => docker.clone().into(),
                View::Settings => cx.new(|_| SettingsView).into(),
                view => cx.new(|_| PendingView::new(view)).into(),
            };
            (view, entity)
        });

        Self {
            focus_handle,
            active: View::Summary,
            collapsed: false,
            explore,
            docker,
            docker_availability: None,
            views,
            status_bar: cx.new(|cx| StatusBar::new(state.clone(), cx)),
            state,
            _subscriptions: [appearance, events, observe],
        }
    }

    fn go_to(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        self.active = view;
        if view == View::Explore {
            self.explore
                .update(cx, |explore, cx| explore.focus(window, cx));
        } else if view == View::Docker {
            self.docker
                .update(cx, |docker, cx| docker.focus(window, cx));
            self.state.update(cx, |state, cx| {
                if state.docker.snapshot.is_none() && state.docker.loading.is_none() {
                    state.load_docker(cx);
                }
            });
        } else {
            self.focus_handle.focus(window, cx);
        }
        if view == View::Clean {
            self.state.update(cx, |state, cx| {
                if state.clean.analysis.is_none() {
                    state.analyze(cx);
                }
            });
        }
        cx.notify();
    }

    fn find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.active, View::Summary | View::Explore) {
            self.go_to(View::Explore, window, cx);
            self.explore
                .update(cx, |explore, cx| explore.focus_search(window, cx));
        }
    }

    fn rescan(&mut self, cx: &mut Context<Self>) {
        match self.active {
            View::Summary | View::Explore => {
                self.state.update(cx, |state, cx| state.rescan(cx));
            }
            View::Clean => self.state.update(cx, |state, cx| state.analyze(cx)),
            View::Docker => self.state.update(cx, |state, cx| state.load_docker(cx)),
            _ => {}
        }
    }

    fn handle_event(&mut self, event: &StateEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            StateEvent::Navigate(view) => self.go_to(*view, window, cx),
            StateEvent::ScanFailed(path, message) => {
                let title = tr(
                    "scan-failed",
                    [("path", path.display().to_string().into())],
                    cx,
                );
                let note = Notification::error(message.clone()).title(title);
                window.push_notification(note, cx);
            }
            StateEvent::Deleted(report, mode) => self.notify_deleted(report, *mode, window, cx),
            StateEvent::Cleaned => self.notify_cleaned(window, cx),
            StateEvent::DockerRemoved(report) => self.notify_docker(report, window, cx),
        }
    }

    fn notify_docker(&self, report: &DockerReport, window: &mut Window, cx: &mut Context<Self>) {
        if !report.removed.is_empty() {
            let size = format::size(report.freed, cx);
            let text = tr("docker-done", [("size", size.into())], cx);
            window.push_notification(Notification::success(text), cx);
        }
        if !report.cancelled.is_empty() {
            let text = tr(
                "docker-cancelled",
                [("n", report.cancelled.len().into())],
                cx,
            );
            window.push_notification(Notification::warning(text), cx);
        }
        for (removal, error) in &report.failed {
            let text = tr(
                "docker-failed",
                [
                    ("item", removal_label(removal, cx).to_string().into()),
                    ("error", error.clone().into()),
                ],
                cx,
            );
            window.push_notification(Notification::error(text), cx);
        }
    }

    /// En Limpieza ya se ve el resultado: solo avisa desde otra vista.
    fn notify_cleaned(&self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.state.read(cx);
        let Some(result) = state.clean.result.as_ref() else {
            return;
        };
        if self.active == View::Clean {
            return;
        }
        let key = match result.mode {
            DeleteMode::ToTrash => "delete-done-trash",
            DeleteMode::Permanent => "delete-done",
        };
        let size = format::size(result.outcome.size, cx);
        let mut text = tr(key, [("size", size.into())], cx).to_string();
        let left = result.outcome.count(false) + result.outcome.count(true);
        let note = if left > 0 {
            text = format!("{text} {}", tr("clean-left", [("n", left.into())], cx));
            Notification::warning(text)
        } else {
            Notification::success(text)
        };
        let shell = cx.weak_entity();
        let note = note.on_click(move |_, window, cx| {
            let _ = shell.update(cx, |shell, cx| shell.go_to(View::Clean, window, cx));
        });
        window.push_notification(note, cx);
    }

    fn notify_deleted(
        &self,
        report: &CleanReport,
        mode: DeleteMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !report.done.is_empty() {
            let key = match mode {
                DeleteMode::ToTrash => "delete-done-trash",
                DeleteMode::Permanent => "delete-done",
            };
            let size = format::size(report.done_size(), cx);
            let text = tr(key, [("size", size.into())], cx);
            window.push_notification(Notification::success(text), cx);
        }
        for failure in &report.failed {
            let error = match &failure.reason {
                FailureReason::Protected => t("delete-failed-protected", cx).to_string(),
                FailureReason::Cancelled => t("delete-failed-cancelled", cx).to_string(),
                FailureReason::Error(message) => message.clone(),
            };
            let path = format::path(&failure.item.path, &self.state.read(cx).home);
            let text = tr(
                "delete-failed",
                [("path", path.into()), ("error", error.into())],
                cx,
            );
            window.push_notification(Notification::error(text), cx);
        }
    }

    fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.collapsed = !self.collapsed;
        cx.notify();
    }

    fn nav_item(&self, view: View, cx: &mut Context<Self>) -> NavItem {
        let unavailable = view == View::Docker
            && self
                .docker_availability
                .is_some_and(|a| a != Availability::Available);
        NavItem::new(
            view.title_key(),
            view.icon(),
            t(view.title_key(), cx),
            view.shortcut(),
        )
        .active(view == self.active)
        .collapsed(self.collapsed)
        .badge(unavailable.then(|| t("nav-unavailable", cx)))
        .on_click(cx.listener(move |this, _, window, cx| this.go_to(view, window, cx)))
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
            .on_action(cx.listener(|this, _: &GoToSummary, window, cx| {
                this.go_to(View::Summary, window, cx)
            }))
            .on_action(cx.listener(|this, _: &GoToExplore, window, cx| {
                this.go_to(View::Explore, window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &GoToClean, window, cx| this.go_to(View::Clean, window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &GoToApps, window, cx| this.go_to(View::Apps, window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &GoToDocker, window, cx| {
                    this.go_to(View::Docker, window, cx)
                }),
            )
            .on_action(
                cx.listener(|this, _: &GoToNode, window, cx| this.go_to(View::Node, window, cx)),
            )
            .on_action(cx.listener(|this, _: &GoToSettings, window, cx| {
                this.go_to(View::Settings, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ToggleSidebar, _, cx| this.toggle_sidebar(cx)))
            .on_action(cx.listener(|this, _: &Rescan, _, cx| this.rescan(cx)))
            .on_action(cx.listener(|this, _: &Find, window, cx| this.find(window, cx)))
            .on_action(cx.listener(|this, _: &CancelTask, _, cx| {
                this.state.update(cx, |state, _| state.cancel_task());
            }))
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
            .child(self.status_bar.clone())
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

#[cfg(test)]
mod scan_tests;

#[cfg(test)]
mod clean_tests;

#[cfg(test)]
mod docker_tests;
