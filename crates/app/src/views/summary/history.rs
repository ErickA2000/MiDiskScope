//! Tarjeta «Desde el último escaneo»: cuánto cambió la carpeta y dónde.

use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, Icon};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement as _, Styled,
};
use midiskscope_scanner::Comparison;

use super::SummaryView;
use crate::format;
use crate::i18n::{t, tr};
use crate::state::Scan;
use crate::theme::DesignTokens as _;
use crate::ui_kit::{card, card_header};
use crate::views::View;

impl SummaryView {
    pub(super) fn render_history(
        &self,
        scan: &Scan,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement> {
        let history = scan.history.as_ref()?;
        let comparison = &history.comparison;
        let theme = cx.theme();
        let home = &self.state.read(cx).home;
        let previous = format::exact_date(comparison.previous_at, cx);
        let trailing = div()
            .text_size(px(12.))
            .text_color(theme.muted_foreground)
            .child(tr(
                "history-previous",
                [("date", previous.to_string().into())],
                cx,
            ));
        let total = tr(
            "history-total",
            [
                ("before", format::size(comparison.before, cx).into()),
                ("after", format::size(comparison.after, cx).into()),
                ("delta", format::size_delta(comparison.delta(), cx).into()),
            ],
            cx,
        );

        let rows: Vec<_> = comparison
            .changes
            .iter()
            .enumerate()
            .map(|(index, change)| {
                let path = scan.root.join(&change.path);
                let label: SharedString = format::path(&path, home).into();
                let delta = format::size_delta(change.delta(), cx);
                let (icon, color) = if change.delta() > 0 {
                    (IconName::TrendingUp, theme.error_text())
                } else {
                    (IconName::TrendingDown, theme.accent_text())
                };
                let before_after = tr(
                    "history-before-after",
                    [
                        ("before", format::size(change.before, cx).into()),
                        ("after", format::size(change.after, cx).into()),
                    ],
                    cx,
                );
                let (hover, ring) = (theme.surface_hover(), theme.ring);
                div()
                    .id(("history-change", index))
                    .role(gpui_kit::Role::Link)
                    .aria_label(SharedString::from(format!("{label}: {delta}")))
                    .tab_index(0)
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .h(px(34.))
                    .px(px(16.))
                    .border_t_1()
                    .border_color(theme.border)
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .focus_visible(move |style| style.border_color(ring))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let path = path.clone();
                        this.state.update(cx, |state, cx| {
                            let found = state
                                .scan
                                .as_ref()
                                .and_then(|scan| scan.tree.read().find(&path));
                            if let Some(id) = found {
                                state.select(id, cx);
                            }
                        });
                        this.navigate(View::Explore, cx);
                    }))
                    .child(Icon::new(icon).size(px(14.)).text_color(color))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_family(theme.mono_font_family.clone())
                            .text_size(px(12.))
                            .child(label),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme.muted_foreground)
                            .child(before_after),
                    )
                    .child(
                        div()
                            .w(px(96.))
                            .text_right()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(delta),
                    )
            })
            .collect();
        let is_empty = rows.is_empty();
        let no_changes = tr(
            "history-no-changes",
            [("size", format::size(Comparison::MIN_CHANGE, cx).into())],
            cx,
        );

        Some(
            card(cx)
                .flex_none()
                .child(card_header(
                    t("history-title", cx),
                    Some(trailing.into_any_element()),
                    cx,
                ))
                .child(
                    div()
                        .px(px(16.))
                        .py(px(10.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(total),
                )
                .map(|this| {
                    if is_empty {
                        this.child(
                            div()
                                .px(px(16.))
                                .pb(px(12.))
                                .text_size(px(12.))
                                .text_color(theme.muted_foreground)
                                .child(no_changes),
                        )
                    } else {
                        this.children(rows)
                    }
                }),
        )
    }
}

#[cfg(test)]
mod tests;
