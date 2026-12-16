//! Tarjeta «Evolución» (MEJORAS E8): el total de la carpeta en cada escaneo completo. Solo hay
//! puntos de escaneos que lanza el usuario; nada se vigila en segundo plano (DISENO.md §11).

use chrono::{Local, TimeZone as _};
use gpui_kit::component::chart::AreaChart;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{div, px, App, Context, IntoElement, ParentElement, SharedString, Styled};
use midiskscope_core::ByteSize;
use midiskscope_scanner::HistoryPoint;

use super::SummaryView;
use crate::format;
use crate::i18n::{language, t, tr, Language};
use crate::state::Scan;
use crate::theme::DesignTokens as _;
use crate::ui_kit::{card, card_header};

/// Margen del eje vertical: el uso cambia poco entre escaneos y empezar en cero aplanaría la
/// línea. `(mínimo, máximo)` en bytes.
pub fn y_range(points: &[HistoryPoint]) -> (f64, f64) {
    let sizes = points.iter().map(|p| p.size as f64);
    let min = sizes.clone().fold(f64::INFINITY, f64::min);
    let max = sizes.fold(0.0, f64::max);
    let margin = ((max - min) * 0.2).max(max * 0.01).max(1.0);
    ((min - margin).max(0.0), max + margin)
}

/// «3 escaneos desde el 02/03/2026».
fn trailing(points: &[HistoryPoint], cx: &App) -> SharedString {
    let since = points.first().map_or(0, |p| p.taken_at);
    tr(
        "evolution-count",
        [
            ("n", points.len().into()),
            ("date", format::date(since, cx).to_string().into()),
        ],
        cx,
    )
}

/// El eje agrupa los puntos por su etiqueta: dos escaneos del mismo día se distinguen con
/// espacios de ancho cero, que no se ven.
fn unique_labels(labels: &mut [(SharedString, SharedString, SharedString)]) {
    for i in 1..labels.len() {
        let original = |label: &SharedString| label.trim_end_matches('\u{200B}').to_owned();
        let this = original(&labels[i].0);
        let repeated = labels[..i]
            .iter()
            .filter(|l| original(&l.0) == this)
            .count();
        if repeated > 0 {
            labels[i].0 = format!("{}{}", labels[i].0, "\u{200B}".repeat(repeated)).into();
        }
    }
}

impl SummaryView {
    /// `None` con menos de dos escaneos: una línea necesita dos puntos.
    pub(super) fn render_evolution(
        &self,
        scan: &Scan,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement> {
        let points = scan.timeline.clone();
        if points.len() < 2 {
            return None;
        }
        let theme = cx.theme();
        let color = theme.accent_text();
        let (min, max) = y_range(&points);
        let trailing = div()
            .text_size(px(12.))
            .text_color(theme.muted_foreground)
            .child(trailing(&points, cx));
        // El gráfico pinta fuera de un contexto con el idioma: los textos se preparan aquí.
        // Si todos son del mismo día, el eje muestra la hora.
        let same_day = points
            .iter()
            .all(|p| format::date(p.taken_at, cx) == format::date(points[0].taken_at, cx));
        let axis = |taken_at: i64| -> SharedString {
            match Local.timestamp_opt(taken_at, 0).single() {
                Some(date) if same_day => date.format("%H:%M").to_string().into(),
                _ => format::date(taken_at, cx),
            }
        };
        let mut labels: Vec<(SharedString, SharedString, SharedString)> = points
            .iter()
            .map(|p| {
                (
                    axis(p.taken_at),
                    format::exact_date(p.taken_at, cx),
                    format::size(p.size, cx).into(),
                )
            })
            .collect();
        unique_labels(&mut labels);
        let separator = match language(cx) {
            Language::Spanish => ',',
            Language::English => '.',
        };
        let data: Vec<(usize, HistoryPoint)> = points.iter().copied().enumerate().collect();
        let (dates, tips, values) = (labels.clone(), labels.clone(), labels);
        let chart = AreaChart::new(data)
            .id("summary-evolution")
            .accessibility_label(t("evolution-title", cx))
            .x(move |(i, _)| dates[*i].0.clone())
            .y(|(_, point)| point.size as f64)
            .stroke(color)
            .fill(color.opacity(0.15))
            .linear()
            .y_domain(min, max)
            .y_axis(true)
            .y_tick_count(3)
            .y_tick_format(move |value| ByteSize(value.max(0.0) as u64).format(separator))
            .x_tick_count(points.len().min(6))
            .tooltip_title(move |(i, _)| tips[*i].1.clone())
            .tooltip_value(move |(i, _), _, _| values[*i].2.clone());
        Some(
            card(cx)
                .flex_none()
                .child(card_header(
                    t("evolution-title", cx),
                    Some(trailing.into_any_element()),
                    cx,
                ))
                .child(div().h(px(180.)).px(px(16.)).py(px(12.)).child(chart)),
        )
    }
}

#[cfg(test)]
mod tests;
