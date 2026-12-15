//! Temas Noche (oscuro) y Lavanda (claro) sobre el sistema de temas de gpui-component.

use std::rc::Rc;

use gpui_kit::component::{Theme, ThemeMode, ThemeSet};
use gpui_kit::{rgb, App, Hsla, Window};
use midiskscope_core::Category;
use serde::{Deserialize, Serialize};

use crate::settings::Settings;

const THEMES: &str = include_str!("../themes/midiskscope.json");

/// Tema elegido por el usuario en Ajustes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemePreference {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemePreference {
    pub const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];

    pub fn current(cx: &App) -> Self {
        Settings::get(cx).theme
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::System => "theme-system",
            Self::Light => "theme-light",
            Self::Dark => "theme-dark",
        }
    }

    /// Guarda la preferencia y la aplica.
    pub fn set(self, window: &mut Window, cx: &mut App) {
        Settings::update(cx, |settings| settings.theme = self);
        self.apply(window, cx);
    }

    /// Reaplica la preferencia; se llama también cuando cambia el tema del sistema.
    pub fn apply(self, window: &mut Window, cx: &mut App) {
        match self {
            Self::System => Theme::sync_system_appearance(Some(window), cx),
            Self::Light => Theme::change(ThemeMode::Light, Some(window), cx),
            Self::Dark => Theme::change(ThemeMode::Dark, Some(window), cx),
        }
    }
}

/// Tokens del diseño que en gpui-component tienen otro nombre.
pub trait DesignTokens {
    /// `text.secondary`
    fn text_secondary(&self) -> Hsla;
    /// `accent.text`, también la barra de selección.
    fn accent_text(&self) -> Hsla;
    /// `accent.subtle`
    fn accent_subtle(&self) -> Hsla;
    /// `bg.surface`
    fn surface(&self) -> Hsla;
    /// `bg.surfaceHover`
    fn surface_hover(&self) -> Hsla;
    /// `status.error` como texto o icono.
    fn error_text(&self) -> Hsla;
    /// `track`: fondo de barras.
    fn track(&self) -> Hsla;
    /// `cat.*` (DISENO.md §2.1).
    fn category(&self, category: Category) -> Hsla;
}

impl DesignTokens for Theme {
    fn text_secondary(&self) -> Hsla {
        self.sidebar_foreground
    }

    fn accent_text(&self) -> Hsla {
        self.sidebar_primary
    }

    fn accent_subtle(&self) -> Hsla {
        self.sidebar_accent
    }

    fn surface(&self) -> Hsla {
        self.secondary
    }

    fn surface_hover(&self) -> Hsla {
        self.secondary_hover
    }

    fn error_text(&self) -> Hsla {
        if self.mode.is_dark() {
            rgb(0xFF6B8B).into()
        } else {
            self.danger
        }
    }

    fn track(&self) -> Hsla {
        self.skeleton
    }

    fn category(&self, category: Category) -> Hsla {
        let (dark, light) = match category {
            Category::Video => (0xE5484D, 0xCE2C31),
            Category::Image => (0xF76B15, 0xCC4E00),
            Category::Audio => (0xFFC53D, 0xAB6400),
            Category::Document => (0x46A758, 0x2A7E3B),
            Category::Code => (0x12A594, 0x067A6F),
            Category::Archive => (0x0090FF, 0x0D74CE),
            Category::Binary => (0x8E4EC6, 0x8145B5),
            Category::Cache => (0xD6409F, 0xC2298A),
            Category::System => (0x8B8D98, 0x60646C),
            Category::Other => (0x5B5B66, 0xB4B0C0),
        };
        rgb(if self.mode.is_dark() { dark } else { light }).into()
    }
}

/// Texto legible (negro o blanco) sobre `background`: el de más contraste.
pub fn text_on(background: Hsla) -> Hsla {
    let (black, white): (Hsla, Hsla) = (rgb(0x000000).into(), rgb(0xFFFFFF).into());
    if contrast(black, background) >= contrast(white, background) {
        black
    } else {
        white
    }
}

pub fn init(cx: &mut App) {
    let set: ThemeSet = serde_json::from_str(THEMES).expect("tema embebido no válido");
    Theme::update(cx, |theme| {
        for config in set.themes {
            if config.mode.is_dark() {
                theme.dark_theme = Rc::new(config);
            } else {
                theme.light_theme = Rc::new(config);
            }
        }
    });
}

/// Contraste WCAG entre dos colores, de 1 a 21.
pub fn contrast(a: Hsla, b: Hsla) -> f32 {
    let luminance = |color: Hsla| {
        let color = color.to_rgb();
        let linear = |c: f32| {
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
    };
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[cfg(test)]
mod tests;
