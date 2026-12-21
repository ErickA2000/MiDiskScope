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
mod window_geometry;

use std::time::Instant;

use gpui_kit::component::TitleBar;
use gpui_kit::{
    application, px, size, App, AppContext as _, QuitMode, Window, WindowDecorations, WindowOptions,
};

use crate::shell::Shell;

fn main() {
    let started = Instant::now();
    logging::init();
    application()
        .with_assets(assets::Assets)
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            init(cx);
            open_main_window(started, cx);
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

/// Anota en el registro lo que tarda la ventana en estar pintada desde que arrancó el proceso
/// (objetivo de DISENO §10: menos de 500 ms). Ver `docs/RENDIMIENTO.md`.
fn log_startup(started: Instant, window: &mut Window) {
    // El primer fotograma pinta la ventana; el siguiente ya la tiene en pantalla.
    window.on_next_frame(move |window, _| {
        window.on_next_frame(move |_, _| {
            tracing::info!(
                target: "rendimiento",
                "ventana visible en {} ms",
                started.elapsed().as_millis()
            );
        });
    });
}

fn open_main_window(started: Instant, cx: &mut App) {
    let mut options = WindowOptions {
        window_bounds: Some(window_geometry::initial_bounds(cx)),
        window_min_size: Some(size(
            px(window_geometry::MIN_SIZE.0),
            px(window_geometry::MIN_SIZE.1),
        )),
        app_id: Some("midiskscope".into()),
        // La barra de título es propia: sin esto, KDE y X11 añadirían otra encima.
        window_decorations: Some(WindowDecorations::Client),
        ..TitleBar::window_options()
    };
    if let Some(titlebar) = options.titlebar.as_mut() {
        titlebar.title = Some("MiDiskScope".into());
    }

    let window = gpui_kit::open_window(options, cx, move |window, cx| {
        log_startup(started, window);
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
