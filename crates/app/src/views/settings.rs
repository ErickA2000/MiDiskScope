use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{div, px, Context, IntoElement, ParentElement, Render, Styled, Window};

use super::View;
use crate::i18n::t;
use crate::theme::{DesignTokens as _, ThemePreference};
use crate::ui_kit::{view_layout, Segmented};

pub struct SettingsView;

impl Render for SettingsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = t(View::Settings.title_key(), cx);
        let current = ThemePreference::current(cx);
        let theme_label = t("settings-theme", cx);
        let options = ThemePreference::ALL.map(|preference| t(preference.label_key(), cx));
        let selected = ThemePreference::ALL.iter().position(|p| *p == current);
        let theme = cx.theme();

        view_layout(title, cx).p(px(24.)).child(
            div()
                .max_w(px(560.))
                .bg(theme.surface())
                .border_1()
                .border_color(theme.border)
                .rounded(px(6.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .h(px(44.))
                        .px(px(16.))
                        .border_b_1()
                        .border_color(theme.border)
                        .text_size(px(12.))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(theme.text_secondary())
                        .child(t("settings-general", cx).to_uppercase()),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .min_h(px(56.))
                        .px(px(16.))
                        .child(div().flex_1().child(theme_label.clone()))
                        .child(
                            Segmented::new("theme", theme_label, options, selected).on_select(
                                |index, window, cx| ThemePreference::ALL[index].set(window, cx),
                            ),
                        ),
                ),
        )
    }
}
