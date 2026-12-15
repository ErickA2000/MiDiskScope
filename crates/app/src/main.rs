#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod assets;
mod format;
mod i18n;
mod logging;
mod settings;
mod shell;
mod state;
mod status_bar;
mod theme;
mod ui_kit;
mod views;
mod widgets;

use gpui_kit::component::TitleBar;
use gpui_kit::{
    application, px, size, App, AppContext as _, Bounds, QuitMode, WindowBounds, WindowDecorations,
    WindowOptions,
};

use crate::shell::Shell;

fn main() {
    logging::init();
    application()
        .with_assets(assets::Assets)
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx: &mut App| {
            init(cx);
            open_main_window(cx);
            cx.activate(true);
        });
}

/// Inicializa componentes, ajustes, textos, tema y atajos. También la usan los tests.
fn init(cx: &mut App) {
    gpui_kit::init(cx);
    settings::init(cx);
    i18n::init(cx);
    theme::init(cx);
    actions::init(cx);
}

fn open_main_window(cx: &mut App) {
    let mut options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(1280.), px(800.)),
            cx,
        ))),
        window_min_size: Some(size(px(960.), px(600.))),
        app_id: Some("midiskscope".into()),
        // La barra de título es propia: sin esto, KDE y X11 añadirían otra encima.
        window_decorations: Some(WindowDecorations::Client),
        ..TitleBar::window_options()
    };
    if let Some(titlebar) = options.titlebar.as_mut() {
        titlebar.title = Some("MiDiskScope".into());
    }

    let window = gpui_kit::open_window(options, cx, |window, cx| {
        cx.new(|cx| Shell::new(window, cx))
    });
    cx.spawn(async move |cx| {
        if let Err(error) = window.await {
            eprintln!(
                "MiDiskScope no pudo abrir la ventana: {error:#}\n\
                 Comprueba que hay una GPU compatible (Vulkan en Linux, DirectX 11 en Windows)."
            );
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
}
