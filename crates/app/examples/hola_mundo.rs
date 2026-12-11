//! "Hello World" oficial de GPUI (PLANIFICACION.md §3.2), adaptado a gpui-kit.
//! Sirve para comprobar el entorno: `cargo run -p midiskscope --example hola_mundo`.

use gpui_kit::{
    application, div, px, rgb, size, App, AppContext as _, Bounds, Context, IntoElement,
    ParentElement, QuitMode, Render, SharedString, Styled, TaskExt as _, Window, WindowBounds,
    WindowOptions,
};

struct HelloWorld {
    text: SharedString,
}

impl Render for HelloWorld {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .justify_center()
            .items_center()
            .bg(rgb(0x505050))
            .text_xl()
            .text_color(rgb(0xffffff))
            .child(format!("Hello, {}!", self.text))
    }
}

fn main() {
    application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx: &mut App| {
            let bounds = Bounds::centered(None, size(px(500.0), px(500.0)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                |_, cx| {
                    cx.new(|_| HelloWorld {
                        text: "World".into(),
                    })
                },
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
