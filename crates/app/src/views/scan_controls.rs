//! Controles de escaneo que comparten Resumen y Explorar.

use std::path::PathBuf;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{Sizable as _, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, App, Entity, IntoElement, ParentElement, PathPromptOptions, Styled, Window,
};

use crate::i18n::{t, tr};
use crate::settings::Settings;
use crate::state::{AppState, ScanStatus};
use crate::ui_kit::EmptyState;

pub fn start_scan(state: &Entity<AppState>, root: PathBuf, cx: &mut App) {
    state.update(cx, |state, cx| state.start_scan(root, cx));
}

/// Abre el selector de carpetas del sistema y escanea la elegida.
pub fn choose_folder(state: Entity<AppState>, window: &mut Window, cx: &mut App) {
    pick_folder(window, cx, move |path, cx| start_scan(&state, path, cx));
}

/// Abre el selector de carpetas del sistema y pasa la elegida a `on_pick`. Si el selector
/// falla, lo avisa con una notificación.
pub fn pick_folder(
    window: &mut Window,
    cx: &mut App,
    on_pick: impl FnOnce(PathBuf, &mut App) + 'static,
) {
    pick(true, window, cx, on_pick);
}

/// Como [`pick_folder`], pero con un archivo.
pub fn pick_file(
    window: &mut Window,
    cx: &mut App,
    on_pick: impl FnOnce(PathBuf, &mut App) + 'static,
) {
    pick(false, window, cx, on_pick);
}

fn pick(
    directories: bool,
    window: &mut Window,
    cx: &mut App,
    on_pick: impl FnOnce(PathBuf, &mut App) + 'static,
) {
    let paths = cx.prompt_for_paths(PathPromptOptions {
        files: !directories,
        directories,
        multiple: false,
        prompt: None,
    });
    window
        .spawn(cx, async move |cx| {
            let error = match paths.await {
                Ok(Ok(paths)) => {
                    if let Some(path) = paths.and_then(|paths| paths.into_iter().next()) {
                        let _ = cx.update(|_, cx| on_pick(path, cx));
                    }
                    return;
                }
                Ok(Err(error)) => error.to_string(),
                Err(_) => return, // la ventana del selector se cerró sin respuesta
            };
            let _ = cx.update(|window, cx| {
                let text = tr("scan-picker-failed", [("error", error.into())], cx);
                window.push_notification(Notification::error(text), cx);
            });
        })
        .detach();
}

/// Menú con las unidades, la carpeta personal y «Elegir carpeta…».
pub fn scan_menu(state: &Entity<AppState>, cx: &App) -> impl IntoElement {
    let state = state.clone();
    Button::new("scan-other")
        .small()
        .icon(IconName::FolderOpen)
        .label(t("action-scan-other", cx))
        .dropdown_menu(move |mut menu, _, cx| {
            let (home, drives) = {
                let state = state.read(cx);
                (state.home.clone(), state.drives.clone().unwrap_or_default())
            };
            let scan_item = |label: String, path: PathBuf| {
                let state = state.clone();
                PopupMenuItem::new(label)
                    .on_click(move |_, _, cx| start_scan(&state, path.clone(), cx))
            };
            menu = menu.item(scan_item(home.display().to_string(), home.clone()));
            for drive in drives {
                let label = drive.mount_point.display().to_string();
                menu = menu.item(scan_item(label, drive.mount_point));
            }
            let state = state.clone();
            menu.separator().item(
                PopupMenuItem::new(t("action-choose-folder", cx))
                    .on_click(move |_, window, cx| choose_folder(state.clone(), window, cx)),
            )
        })
}

pub fn rescan_button(state: &Entity<AppState>, cx: &App) -> impl IntoElement {
    let state = state.clone();
    Button::new("rescan")
        .small()
        .icon(IconName::RefreshCw)
        .label(t("action-rescan", cx))
        .on_click(move |_, _, cx| state.update(cx, |state, cx| state.rescan(cx)))
}

/// Estado vacío o de error con los botones para empezar a escanear.
pub fn start_screen(state: &Entity<AppState>, text_key: &str, cx: &App) -> impl IntoElement {
    let app = state.read(cx);
    let failed = app.scan.as_ref().and_then(|scan| match &scan.status {
        ScanStatus::Failed(message) => Some((scan.root.clone(), message.clone())),
        _ => None,
    });
    let settings = Settings::get(cx);
    let home = settings.start_folder(&app.home);
    let hint = tr(
        "scan-home-hint",
        [("path", home.display().to_string().into())],
        cx,
    );
    let scan_label = match &settings.start_folder {
        None => t("action-scan-home", cx),
        Some(folder) => {
            let name = folder.file_name().unwrap_or(folder.as_os_str());
            let name = name.to_string_lossy().into_owned();
            tr("action-scan-start", [("name", name.into())], cx)
        }
    };
    let screen = match &failed {
        Some((root, message)) => EmptyState::new(
            IconName::CircleX,
            tr(
                "scan-failed",
                [("path", root.display().to_string().into())],
                cx,
            ),
            message.clone().into(),
        )
        .error(),
        None => EmptyState::new(IconName::ScanLine, t("empty-title", cx), t(text_key, cx)),
    };
    let retry = failed.map(|(root, _)| {
        let state = state.clone();
        Button::new("retry")
            .label(t("action-retry", cx))
            .on_click(move |_, _, cx| start_scan(&state, root.clone(), cx))
    });
    let (scan_home, choose) = (state.clone(), state.clone());
    screen
        .when_some(retry, |screen, retry| screen.action(retry))
        .action(
            Button::new("scan-home")
                .primary()
                .icon(IconName::ScanLine)
                .label(scan_label)
                .tooltip(hint)
                .on_click(move |_, _, cx| start_scan(&scan_home, home.clone(), cx)),
        )
        .action(
            Button::new("choose-folder")
                .icon(IconName::FolderOpen)
                .label(t("action-choose-folder", cx))
                .on_click(move |_, window, cx| choose_folder(choose.clone(), window, cx)),
        )
}

/// Pantalla de [`start_screen`] centrada en el espacio disponible.
pub fn centered(content: impl IntoElement) -> impl IntoElement {
    div()
        .flex()
        .flex_1()
        .min_h(px(220.))
        .items_center()
        .justify_center()
        .child(content)
}
