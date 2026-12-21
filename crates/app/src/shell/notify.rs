//! Avisos al terminar borrados y limpiezas.

use gpui_kit::component::notification::Notification;
use gpui_kit::component::WindowExt as _;
use gpui_kit::{Context, Window};
use midiskscope_cleaner::{CleanReport, DeleteMode, FailureReason};
use midiskscope_docker::DockerReport;

use super::Shell;
use crate::format;
use crate::i18n::{t, tr};
use crate::state::CacheCleaned;
use crate::views::{removal_label, View};

impl Shell {
    pub(super) fn notify_docker(
        &self,
        report: &DockerReport,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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
    pub(super) fn notify_cleaned(&self, window: &mut Window, cx: &mut Context<Self>) {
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

    pub(super) fn notify_deleted(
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

    pub(super) fn notify_node_cache(
        &self,
        cleaned: &CacheCleaned,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tool = cleaned.kind.name();
        let note = match &cleaned.result {
            Ok(freed) => {
                let size = format::size(*freed, cx);
                let text = tr(
                    "node-cache-done",
                    [("tool", tool.into()), ("size", size.into())],
                    cx,
                );
                Notification::success(text)
            }
            Err(error) => {
                let text = tr(
                    "node-cache-failed",
                    [("tool", tool.into()), ("error", error.clone().into())],
                    cx,
                );
                Notification::error(text)
            }
        };
        window.push_notification(note, cx);
    }
}
