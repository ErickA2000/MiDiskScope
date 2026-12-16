//! Botón «Exportar» con el menú JSON / CSV, y el guardado del informe (MEJORAS E7).

use std::path::PathBuf;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{Disableable as _, Sizable as _, WindowExt as _};
use gpui_kit::{App, AppContext as _, Entity, IntoElement, Window};

use crate::i18n::{t, tr};
use crate::state::{AppState, Export, ExportFormat};

/// Qué exporta un botón: el informe en el formato elegido, si lo hay.
pub type MakeExport = fn(&AppState, ExportFormat) -> Option<Export>;

/// Botón con un menú de formatos. Desactivado si ahora no hay nada que exportar.
pub fn export_button(
    id: &'static str,
    state: &Entity<AppState>,
    make: MakeExport,
    cx: &App,
) -> impl IntoElement {
    let available = make(state.read(cx), ExportFormat::Json).is_some();
    let state = state.clone();
    Button::new(id)
        .small()
        .icon(IconName::Download)
        .label(t("action-export", cx))
        .disabled(!available)
        .dropdown_menu(move |mut menu, _, cx| {
            for format in ExportFormat::ALL {
                let state = state.clone();
                menu = menu.item(PopupMenuItem::new(t(format.label_key(), cx)).on_click(
                    move |_, window, cx| {
                        if let Some(export) = make(state.read(cx), format) {
                            save(export, window, cx);
                        }
                    },
                ));
            }
            menu
        })
}

/// Carpeta en la que se propone guardar.
fn suggested_dir() -> PathBuf {
    dirs::document_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Pregunta dónde guardar el informe y lo escribe. Avisa del resultado con una notificación.
pub fn save(export: Export, window: &mut Window, cx: &mut App) {
    let path = cx.prompt_for_new_path(&suggested_dir(), Some(&export.name));
    window
        .spawn(cx, async move |cx| {
            let path = match path.await {
                Ok(Ok(Some(path))) => path,
                Ok(Ok(None)) | Err(_) => return, // el usuario cerró el selector
                Ok(Err(error)) => {
                    let _ = cx.update(|window, cx| notify_failure(error.to_string(), window, cx));
                    return;
                }
            };
            let target = path.clone();
            let written = cx
                .background_spawn(async move { std::fs::write(&target, export.contents) })
                .await;
            let _ = cx.update(|window, cx| match written {
                Ok(()) => {
                    let text = tr(
                        "export-done",
                        [("path", path.display().to_string().into())],
                        cx,
                    );
                    window.push_notification(Notification::success(text), cx);
                }
                Err(error) => notify_failure(error.to_string(), window, cx),
            });
        })
        .detach();
}

fn notify_failure(error: String, window: &mut Window, cx: &mut App) {
    let text = tr("export-failed", [("error", error.into())], cx);
    window.push_notification(Notification::error(text), cx);
}
