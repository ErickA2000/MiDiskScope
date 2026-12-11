//! Temas Noche (oscuro) y Lavanda (claro) sobre el sistema de temas de gpui-component.

use std::rc::Rc;

use gpui_kit::component::{Theme, ThemeMode, ThemeSet};
use gpui_kit::{App, Global, Hsla, Window};

const THEMES: &str = include_str!("../themes/midiskscope.json");

/// Tema elegido por el usuario en Ajustes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemePreference {
    #[default]
    System,
    Light,
    Dark,
}

impl Global for ThemePreference {}

impl ThemePreference {
    pub const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];

    pub fn current(cx: &App) -> Self {
        *cx.global::<Self>()
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::System => "theme-system",
            Self::Light => "theme-light",
            Self::Dark => "theme-dark",
        }
    }

    pub fn set(self, window: &mut Window, cx: &mut App) {
        cx.set_global(self);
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
    cx.set_global(ThemePreference::default());
}
