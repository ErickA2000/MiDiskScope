//! Revisión de accesibilidad: contraste mínimo WCAG AA (DISENO.md §8).

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{Hsla, TestAppContext};
use midiskscope_core::Category;

use super::*;

/// Texto normal: 4,5:1 (WCAG AA).
const MIN_TEXT: f32 = 4.5;

fn themes(cx: &mut TestAppContext) -> Vec<Theme> {
    cx.update(crate::init);
    [ThemeMode::Dark, ThemeMode::Light]
        .into_iter()
        .map(|mode| {
            cx.update(|cx| {
                Theme::change(mode, None, cx);
                Theme::global(cx).clone()
            })
        })
        .collect()
}

#[gpui_kit::test]
fn text_colors_meet_wcag_aa_on_every_background(cx: &mut TestAppContext) {
    for theme in themes(cx) {
        let backgrounds = [
            ("background", theme.background),
            ("surface", theme.surface()),
            ("surface_hover", theme.surface_hover()),
            ("popover", theme.popover),
            ("sidebar", theme.sidebar),
        ];
        let texts = [
            ("foreground", theme.foreground),
            ("muted_foreground", theme.muted_foreground),
            ("text_secondary", theme.text_secondary()),
            ("accent_text", theme.accent_text()),
            ("error_text", theme.error_text()),
            ("success", theme.success),
            ("warning", theme.warning),
            ("link", theme.link),
        ];
        for (bg_name, bg) in backgrounds {
            for (text_name, text) in texts {
                let ratio = contrast(text, bg);
                assert!(
                    ratio >= MIN_TEXT,
                    "{:?}: {text_name} sobre {bg_name} = {ratio:.2}",
                    theme.mode
                );
            }
        }
    }
}

#[gpui_kit::test]
fn filled_buttons_have_readable_text(cx: &mut TestAppContext) {
    for theme in themes(cx) {
        for (name, text, bg) in [
            ("primary", theme.primary_foreground, theme.primary),
            ("danger", theme.danger_foreground, theme.danger),
        ] {
            let ratio = contrast(text, bg);
            assert!(ratio >= MIN_TEXT, "{:?}: {name} = {ratio:.2}", theme.mode);
        }
    }
}

#[gpui_kit::test]
fn text_on_category_colors_is_readable(cx: &mut TestAppContext) {
    for theme in themes(cx) {
        for category in Category::ALL {
            let bg = theme.category(category);
            let ratio = contrast(text_on(bg), bg);
            assert!(
                ratio >= MIN_TEXT,
                "{:?}: {category:?} = {ratio:.2}",
                theme.mode
            );
        }
    }
}

#[test]
fn contrast_matches_the_wcag_reference_values() {
    let black: Hsla = rgb(0x000000).into();
    let white: Hsla = rgb(0xFFFFFF).into();
    assert!((contrast(black, white) - 21.).abs() < 0.01);
    assert!((contrast(white, white) - 1.).abs() < 0.01);
    // #767676 sobre blanco es el gris más claro que cumple AA.
    assert!((contrast(rgb(0x767676).into(), white) - 4.54).abs() < 0.01);
}
