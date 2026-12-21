//! Barra de estado: tarea en curso, progreso y espacio liberado (DISENO.md §3).

use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _};
use gpui_kit::{
    div, px, AnyElement, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement, Render, SharedString, StatefulInteractiveElement as _, Styled, Subscription,
    Task, Window,
};
use midiskscope_cleaner::DeleteMode;
use midiskscope_scanner::{FastFallback, ScanProgress};

use crate::format;
use crate::i18n::{t, tr};
use crate::state::AppState;
use crate::theme::DesignTokens as _;
use crate::views::show_issues;

pub struct StatusBar {
    state: Entity<AppState>,
    /// Mantiene el reloj en marcha aunque el escáner no avise.
    clock: Option<Task<()>>,
    _observe: Subscription,
}

/// Texto del aviso de que el escaneo rápido de NTFS no se pudo usar.
fn fallback_key(reason: &FastFallback) -> &'static str {
    match reason {
        FastFallback::NoPermission => "scan-fast-permission",
        FastFallback::NotWholeDrive => "scan-fast-not-drive",
        FastFallback::Unsupported(_) => "scan-fast-unsupported",
    }
}

impl StatusBar {
    pub fn new(state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        let observe = cx.observe(&state, |this, state, cx| {
            if !state.read(cx).is_scanning() {
                this.clock = None;
            } else if this.clock.is_none() {
                this.clock = Some(cx.spawn(async move |this, cx| loop {
                    cx.background_executor().timer(Duration::from_secs(1)).await;
                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        break;
                    }
                }));
            }
            cx.notify();
        });
        Self {
            state,
            clock: None,
            _observe: observe,
        }
    }

    /// Tarea en curso, con su progreso de 0 a 100 si se conoce.
    fn render_task(
        &self,
        label: SharedString,
        progress: Option<f32>,
        cx: &Context<Self>,
    ) -> Vec<AnyElement> {
        vec![
            Spinner::new().xsmall().into_any_element(),
            div()
                .min_w_0()
                .truncate()
                .text_color(cx.theme().foreground)
                .child(label)
                .into_any_element(),
            div()
                .flex_none()
                .w(px(140.))
                .child(match progress {
                    Some(value) => Progress::new("task-progress").value(value).xsmall(),
                    None => Progress::new("task-progress").loading(true).xsmall(),
                })
                .into_any_element(),
        ]
    }

    fn render_cancel(&self, cx: &mut Context<Self>) -> AnyElement {
        Button::new("cancel-task")
            .xsmall()
            .label(format!("{} Esc", t("action-cancel", cx)))
            .on_click(cx.listener(|this, _, _, cx| {
                this.state.update(cx, |state, _| state.cancel_task());
            }))
            .into_any_element()
    }

    fn render_issues(&self, count: u64, cx: &mut Context<Self>) -> AnyElement {
        let n = format::number(count, cx);
        let label = tr("scan-issues", [("n", n.into())], cx);
        let warning = cx.theme().warning;
        Button::new("issues")
            .xsmall()
            .ghost()
            .text_color(warning)
            .label(format!("{label} · {}", t("action-see", cx)))
            .on_click(cx.listener(|this, _, window, cx| {
                show_issues(&this.state.clone(), window, cx);
            }))
            .into_any_element()
    }

    fn render_left(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let state = self.state.read(cx);
        if let Some(deleting) = &state.deleting {
            let key = match deleting.mode {
                DeleteMode::ToTrash => "delete-running-trash",
                DeleteMode::Permanent => "delete-running",
            };
            let label = tr(key, [("n", deleting.count.into())], cx);
            return self.render_task(label, None, cx);
        }
        if let Some(running) = &state.clean.running {
            let progress = running.progress;
            let fraction = format::fraction(progress.done as u64, progress.total as u64);
            let counters = tr(
                "clean-progress",
                [
                    ("done", format::number(progress.done as u64, cx).into()),
                    ("total", format::number(progress.total as u64, cx).into()),
                    ("size", format::size(progress.size, cx).into()),
                ],
                cx,
            );
            let label = t("clean-running", cx);
            let mut elements = self.render_task(label, Some(fraction * 100.), cx);
            elements.push(div().flex_none().child(counters).into_any_element());
            elements.push(self.render_cancel(cx));
            return elements;
        }
        if let Some(removing) = &state.docker.removing {
            let fraction = format::fraction(removing.done as u64, removing.total as u64);
            let counters = format!(
                "{} / {}",
                format::number(removing.done as u64, cx),
                format::number(removing.total as u64, cx)
            );
            let mut elements =
                self.render_task(t("docker-removing", cx), Some(fraction * 100.), cx);
            elements.push(div().flex_none().child(counters).into_any_element());
            elements.push(self.render_cancel(cx));
            return elements;
        }
        if let Some(kind) = state.node.cleaning {
            let label = tr("node-cleaning", [("tool", kind.name().into())], cx);
            return self.render_task(label, None, cx);
        }
        if state.clean.analyzing.is_some() && !state.is_scanning() {
            let mut elements = self.render_task(t("clean-analyzing", cx), None, cx);
            elements.push(self.render_cancel(cx));
            return elements;
        }
        if state.docker.loading.is_some() && !state.is_scanning() {
            let mut elements = self.render_task(t("docker-loading", cx), None, cx);
            elements.push(self.render_cancel(cx));
            return elements;
        }
        if state.node.search.is_some() && !state.is_scanning() {
            let found = format::number(state.node.projects.len() as u64, cx);
            let label = tr("node-searching-status", [("n", found.into())], cx);
            let mut elements = self.render_task(label, None, cx);
            elements.push(self.render_cancel(cx));
            return elements;
        }
        if state.apps.loading.is_some() && !state.is_scanning() {
            let mut elements = self.render_task(t("apps-loading", cx), None, cx);
            elements.push(self.render_cancel(cx));
            return elements;
        }
        let Some(scan) = &state.scan else {
            return self.render_idle(cx);
        };
        if let Some(subscan) = &scan.subscan {
            let path = scan.tree.read().path(subscan.folder).display().to_string();
            let label = tr("scan-folder-running", [("path", path.into())], cx);
            return self.render_scan_progress(label, subscan.live_progress(), cx);
        }
        let progress = scan.live_progress();
        if !scan.is_running() {
            let mut elements = self.render_idle(cx);
            if let Some(reason) = &scan.fast_fallback {
                elements.push(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_color(cx.theme().warning)
                        .child(t(fallback_key(reason), cx))
                        .into_any_element(),
                );
            }
            if progress.issues > 0 {
                elements.push(self.render_issues(progress.issues, cx));
            }
            return elements;
        }
        let path = scan.root.display().to_string();
        let label = tr("scan-running", [("path", path.into())], cx);
        self.render_scan_progress(label, progress, cx)
    }

    /// Escaneo en curso: el texto, los contadores, los problemas y el botón de cancelar.
    fn render_scan_progress(
        &self,
        label: SharedString,
        progress: ScanProgress,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let counters = tr(
            "scan-counters",
            [
                ("files", format::number(progress.files, cx).into()),
                ("dirs", format::number(progress.dirs, cx).into()),
                ("size", format::size(progress.size, cx).into()),
                ("time", format::duration(progress.elapsed).into()),
            ],
            cx,
        );
        let mut elements = self.render_task(label, None, cx);
        elements.push(
            div()
                .flex_none()
                .whitespace_nowrap()
                .child(counters)
                .into_any_element(),
        );
        if progress.issues > 0 {
            elements.push(self.render_issues(progress.issues, cx));
        }
        elements.push(self.render_cancel(cx));
        elements
    }

    fn render_idle(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        vec![
            Icon::new(IconName::Check)
                .size(px(14.))
                .text_color(cx.theme().muted_foreground)
                .into_any_element(),
            div().child(t("status-idle", cx)).into_any_element(),
        ]
    }
}

impl Render for StatusBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let left = self.render_left(cx);
        let freed = format::size(self.state.read(cx).freed, cx);
        let theme = cx.theme();
        div()
            .id("status-bar")
            .role(gpui_kit::Role::Status)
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
            .children(left)
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap(px(4.))
                    .child(t("status-freed", cx))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.success)
                            .child(freed),
                    ),
            )
            .child(div().text_color(theme.muted_foreground).child("·"))
            .child(
                div()
                    .flex_none()
                    .text_color(theme.muted_foreground)
                    .child(concat!("v", env!("CARGO_PKG_VERSION"))),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;

    use super::*;
    use crate::i18n::{set_language, Language};

    fn reasons() -> [FastFallback; 3] {
        [
            FastFallback::NoPermission,
            FastFallback::NotWholeDrive,
            FastFallback::Unsupported("x".into()),
        ]
    }

    #[test]
    fn each_fallback_reason_has_its_own_key() {
        let keys: Vec<_> = reasons().iter().map(fallback_key).collect();
        assert_eq!(
            keys,
            [
                "scan-fast-permission",
                "scan-fast-not-drive",
                "scan-fast-unsupported"
            ]
        );
    }

    #[gpui_kit::test]
    fn fallback_keys_are_translated_in_both_languages(cx: &mut TestAppContext) {
        cx.update(|cx| {
            for language in [Language::Spanish, Language::English] {
                set_language(language, cx);
                for reason in reasons() {
                    let key = fallback_key(&reason);
                    assert_ne!(t(key, cx).as_ref(), key, "falta {key}");
                }
            }
        });
    }
}
