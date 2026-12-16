//! Tamaño y posición de la ventana entre sesiones (DISENO.md §3, MEJORAS C1).
//!
//! Se guardan en los ajustes al salir y se restauran al abrir, ajustados a la pantalla para
//! que la ventana no quede fuera si cambió el monitor.

use gpui_kit::{point, px, size, App, Bounds, Context, Pixels, Subscription, Window, WindowBounds};
use serde::{Deserialize, Serialize};

use crate::settings::Settings;

/// Tamaño con el que se abre la primera vez.
pub const DEFAULT_SIZE: (f32, f32) = (1280., 800.);
/// Tamaño mínimo de la ventana.
pub const MIN_SIZE: (f32, f32) = (960., 600.);

/// Límites de la ventana en píxeles lógicos. Si estaba maximizada, son los de restaurar.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowGeometry {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    #[serde(default)]
    pub maximized: bool,
}

impl WindowGeometry {
    /// Lo que se guarda de unos límites. A pantalla completa cuenta como maximizada.
    pub fn from_window_bounds(bounds: WindowBounds) -> Self {
        let (bounds, maximized) = match bounds {
            WindowBounds::Windowed(bounds) => (bounds, false),
            WindowBounds::Maximized(bounds) | WindowBounds::Fullscreen(bounds) => (bounds, true),
        };
        Self {
            x: bounds.origin.x.into(),
            y: bounds.origin.y.into(),
            width: bounds.size.width.into(),
            height: bounds.size.height.into(),
            maximized,
        }
    }

    /// Los límites ajustados a `display`: como mucho su tamaño (y nunca menos del mínimo) y
    /// desplazados para quedar dentro. Sin pantalla conocida, solo se aplica el mínimo.
    pub fn fitted(&self, display: Option<Bounds<Pixels>>) -> Bounds<Pixels> {
        let finite = |value: f32, default: f32| if value.is_finite() { value } else { default };
        let mut width = finite(self.width, DEFAULT_SIZE.0).max(MIN_SIZE.0);
        let mut height = finite(self.height, DEFAULT_SIZE.1).max(MIN_SIZE.1);
        let mut x = finite(self.x, 0.);
        let mut y = finite(self.y, 0.);
        if let Some(display) = display {
            let (left, top) = (f32::from(display.origin.x), f32::from(display.origin.y));
            let (screen_w, screen_h) = (
                f32::from(display.size.width),
                f32::from(display.size.height),
            );
            width = width.min(screen_w.max(MIN_SIZE.0));
            height = height.min(screen_h.max(MIN_SIZE.1));
            x = x.min(left + screen_w - width).max(left);
            y = y.min(top + screen_h - height).max(top);
        }
        Bounds {
            origin: point(px(x), px(y)),
            size: size(px(width), px(height)),
        }
    }

    /// Cómo abrir la ventana con estos límites en `display`.
    pub fn window_bounds(&self, display: Option<Bounds<Pixels>>) -> WindowBounds {
        let bounds = self.fitted(display);
        if self.maximized {
            WindowBounds::Maximized(bounds)
        } else {
            WindowBounds::Windowed(bounds)
        }
    }
}

/// Límites con los que abrir la ventana principal: los guardados, o centrada al tamaño
/// predeterminado.
pub fn initial_bounds(cx: &App) -> WindowBounds {
    match Settings::get(cx).window {
        Some(geometry) => {
            let display = cx.primary_display().map(|display| display.bounds());
            geometry.window_bounds(display)
        }
        None => WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(DEFAULT_SIZE.0), px(DEFAULT_SIZE.1)),
            cx,
        )),
    }
}

/// Sigue los límites de `window` y los guarda en los ajustes al cerrar la ventana o salir
/// de la aplicación. Mientras tanto solo se recuerdan en memoria, para no escribir el
/// archivo en cada redimensionado.
pub fn track<T: 'static>(
    window: &mut Window,
    cx: &mut Context<T>,
    last: impl Fn(&mut T) -> &mut Option<WindowGeometry> + Clone + 'static,
) -> [Subscription; 3] {
    let remember = last.clone();
    let bounds = cx.observe_window_bounds(window, move |this, window, _| {
        *remember(this) = Some(WindowGeometry::from_window_bounds(window.window_bounds()));
    });
    let on_quit = last.clone();
    let quit = cx.on_app_quit(move |this, cx| {
        save(*on_quit(this), cx);
        async {}
    });
    // Al cerrar la ventana, la vista se suelta antes de que la aplicación salga.
    let release = cx.on_release(move |this, cx| save(*last(this), cx));
    [bounds, quit, release]
}

/// Guarda `geometry` en los ajustes si se conoce y cambió.
pub fn save(geometry: Option<WindowGeometry>, cx: &mut App) {
    if geometry.is_some() && Settings::get(cx).window != geometry {
        Settings::update(cx, |settings| settings.window = geometry);
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;

    use super::*;

    fn display() -> Bounds<Pixels> {
        Bounds {
            origin: point(px(0.), px(0.)),
            size: size(px(1920.), px(1080.)),
        }
    }

    fn geometry(x: f32, y: f32, width: f32, height: f32) -> WindowGeometry {
        WindowGeometry {
            x,
            y,
            width,
            height,
            maximized: false,
        }
    }

    fn parts(bounds: Bounds<Pixels>) -> (f32, f32, f32, f32) {
        (
            bounds.origin.x.into(),
            bounds.origin.y.into(),
            bounds.size.width.into(),
            bounds.size.height.into(),
        )
    }

    #[test]
    fn bounds_that_fit_are_kept() {
        let fitted = geometry(100., 50., 1200., 700.).fitted(Some(display()));
        assert_eq!(parts(fitted), (100., 50., 1200., 700.));
    }

    #[test]
    fn a_window_from_a_bigger_or_missing_monitor_is_brought_back() {
        let fitted = geometry(3000., 2000., 2500., 1400.).fitted(Some(display()));
        assert_eq!(parts(fitted), (0., 0., 1920., 1080.));
        let fitted = geometry(-500., -300., 1000., 700.).fitted(Some(display()));
        assert_eq!(parts(fitted), (0., 0., 1000., 700.));
        let fitted = geometry(1500., 900., 1000., 700.).fitted(Some(display()));
        assert_eq!(parts(fitted), (920., 380., 1000., 700.));
    }

    #[test]
    fn never_smaller_than_the_minimum_size() {
        let fitted = geometry(0., 0., 200., 100.).fitted(Some(display()));
        assert_eq!(parts(fitted), (0., 0., MIN_SIZE.0, MIN_SIZE.1));
        let fitted = geometry(f32::NAN, 0., f32::INFINITY, 700.).fitted(None);
        assert_eq!(parts(fitted), (0., 0., DEFAULT_SIZE.0, 700.));
    }

    #[test]
    fn maximized_and_fullscreen_are_restored_maximized() {
        let bounds = geometry(10., 20., 1000., 700.).fitted(None);
        let saved = WindowGeometry::from_window_bounds(WindowBounds::Fullscreen(bounds));
        assert!(saved.maximized);
        assert_eq!(saved.window_bounds(None), WindowBounds::Maximized(bounds));
        let saved = WindowGeometry::from_window_bounds(WindowBounds::Windowed(bounds));
        assert_eq!(saved, geometry(10., 20., 1000., 700.));
        assert_eq!(saved.window_bounds(None), WindowBounds::Windowed(bounds));
    }

    #[gpui_kit::test]
    fn save_stores_only_known_geometry(cx: &mut TestAppContext) {
        cx.update(|cx| {
            save(None, cx);
            assert_eq!(Settings::get(cx).window, None);
            let saved = geometry(1., 2., 1000., 700.);
            save(Some(saved), cx);
            assert_eq!(Settings::get(cx).window, Some(saved));
            save(None, cx);
            assert_eq!(Settings::get(cx).window, Some(saved));
        });
    }
}
