//! Números, tamaños, fechas y rutas tal como se muestran al usuario (DISENO.md §9).

use std::path::Path;
use std::time::Duration;

use chrono::{DateTime, Local, TimeZone as _};
use gpui_kit::{App, SharedString};
use midiskscope_core::{ByteSize, Category};

use crate::i18n::{language, t, tr, Language};

pub fn size(bytes: u64, cx: &App) -> String {
    ByteSize(bytes).format(match language(cx) {
        Language::Spanish => ',',
        Language::English => '.',
    })
}

/// Diferencia de tamaño con signo: «+1,2 GiB», «−340 MiB», «0 B».
pub fn size_delta(delta: i64, cx: &App) -> String {
    let amount = size(delta.unsigned_abs(), cx);
    match delta.signum() {
        1 => format!("+{amount}"),
        -1 => format!("\u{2212}{amount}"),
        _ => amount,
    }
}

/// Bytes exactos, para los tooltips.
pub fn exact_size(bytes: u64, cx: &App) -> SharedString {
    tr("size-bytes", [("n", number(bytes, cx).into())], cx)
}

/// Entero con separador de miles.
pub fn number(value: u64, cx: &App) -> String {
    group(
        value,
        match language(cx) {
            Language::Spanish => '.',
            Language::English => ',',
        },
    )
}

fn group(value: u64, separator: char) -> String {
    let digits = value.to_string();
    let mut grouped = String::with_capacity(digits.len() * 4 / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(separator);
        }
        grouped.push(digit);
    }
    grouped
}

/// `part` sobre `total`, de 0 a 1.
pub fn fraction(part: u64, total: u64) -> f32 {
    if total == 0 {
        0.
    } else {
        (part as f64 / total as f64).clamp(0., 1.) as f32
    }
}

/// Porcentaje entero: `43 %`, `<1 %`.
pub fn percent(fraction: f32) -> String {
    let value = fraction * 100.;
    if value > 0. && value < 0.5 {
        "<1 %".into()
    } else {
        format!("{value:.0} %")
    }
}

/// `00:42` o `1:02:03`.
pub fn duration(duration: Duration) -> String {
    let seconds = duration.as_secs();
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

/// «hace 3 meses». `—` si no se conoce.
pub fn relative_date(timestamp: i64, cx: &App) -> SharedString {
    if timestamp <= 0 {
        return "—".into();
    }
    let (key, n) = relative(Local::now().timestamp() - timestamp);
    tr(key, [("n", n.into())], cx)
}

fn relative(seconds: i64) -> (&'static str, i64) {
    const MINUTE: i64 = 60;
    const HOUR: i64 = 60 * MINUTE;
    const DAY: i64 = 24 * HOUR;
    match seconds {
        ..MINUTE => ("date-now", 0),
        MINUTE..HOUR => ("date-minutes", seconds / MINUTE),
        HOUR..DAY => ("date-hours", seconds / HOUR),
        _ => match seconds / DAY {
            days @ ..14 => ("date-days", days),
            days @ ..60 => ("date-weeks", days / 7),
            days @ ..365 => ("date-months", days / 30),
            days => ("date-years", days / 365),
        },
    }
}

pub fn exact_date(timestamp: i64, cx: &App) -> SharedString {
    match Local.timestamp_opt(timestamp, 0).single() {
        Some(date) if timestamp > 0 => date_time(date, cx),
        _ => "—".into(),
    }
}

/// Solo el día: «14/03/2026» o «2026-03-14». `—` si no se conoce.
pub fn date(timestamp: i64, cx: &App) -> SharedString {
    let pattern = match language(cx) {
        Language::Spanish => "%d/%m/%Y",
        Language::English => "%Y-%m-%d",
    };
    match Local.timestamp_opt(timestamp, 0).single() {
        Some(date) if timestamp > 0 => date.format(pattern).to_string().into(),
        _ => "—".into(),
    }
}

pub fn date_time(date: DateTime<Local>, cx: &App) -> SharedString {
    let pattern = match language(cx) {
        Language::Spanish => "%d/%m/%Y, %H:%M",
        Language::English => "%Y-%m-%d, %H:%M",
    };
    date.format(pattern).to_string().into()
}

/// Ruta con el home abreviado a `~`.
pub fn path(path: &Path, home: &Path) -> String {
    match path.strip_prefix(home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".into(),
        Ok(rest) => Path::new("~").join(rest).display().to_string(),
        Err(_) => path.display().to_string(),
    }
}

pub fn category(category: Category, cx: &App) -> SharedString {
    t(
        match category {
            Category::Video => "cat-video",
            Category::Image => "cat-image",
            Category::Audio => "cat-audio",
            Category::Document => "cat-document",
            Category::Code => "cat-code",
            Category::Archive => "cat-archive",
            Category::Binary => "cat-binary",
            Category::Cache => "cat-cache",
            Category::System => "cat-system",
            Category::Other => "cat-other",
        },
        cx,
    )
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;

    use super::*;

    /// Aplica `check` con la aplicación en español y luego en inglés.
    fn both(cx: &mut TestAppContext, mut check: impl FnMut(Language, &mut App)) {
        for language in [Language::Spanish, Language::English] {
            cx.update(|cx| {
                crate::i18n::init(cx);
                crate::i18n::set_language(language, cx);
                check(language, cx);
            });
        }
    }

    #[gpui_kit::test]
    fn size_uses_the_decimal_separator_of_the_language(cx: &mut TestAppContext) {
        both(cx, |language, cx| {
            let expected = match language {
                Language::Spanish => "1,5 KiB",
                Language::English => "1.5 KiB",
            };
            assert_eq!(size(1536, cx), expected);
            assert_eq!(size(0, cx), "0 B");
        });
    }

    #[gpui_kit::test]
    fn number_groups_thousands_with_the_separator_of_the_language(cx: &mut TestAppContext) {
        both(cx, |language, cx| {
            let (sep, sample) = match language {
                Language::Spanish => ('.', "1.234.567"),
                Language::English => (',', "1,234,567"),
            };
            assert_eq!(number(1_234_567, cx), sample);
            assert_eq!(number(999, cx), "999");
            assert_eq!(number(1000, cx), format!("1{sep}000"));
            assert_eq!(number(0, cx), "0");
        });
    }

    #[gpui_kit::test]
    fn exact_size_shows_grouped_bytes(cx: &mut TestAppContext) {
        both(cx, |language, cx| {
            let expected = match language {
                Language::Spanish => "1.234 bytes",
                Language::English => "1,234 bytes",
            };
            assert_eq!(exact_size(1234, cx), expected);
        });
    }

    #[gpui_kit::test]
    fn exact_date_formats_by_language_and_hides_unknown(cx: &mut TestAppContext) {
        let date = Local.with_ymd_and_hms(2024, 3, 5, 14, 7, 0).unwrap();
        both(cx, |language, cx| {
            let expected = match language {
                Language::Spanish => "05/03/2024, 14:07",
                Language::English => "2024-03-05, 14:07",
            };
            assert_eq!(exact_date(date.timestamp(), cx), expected);
            assert_eq!(exact_date(0, cx), "—");
            assert_eq!(exact_date(-5, cx), "—");
        });
    }

    #[gpui_kit::test]
    fn date_shows_only_the_day_in_each_language(cx: &mut TestAppContext) {
        let day = Local.with_ymd_and_hms(2026, 3, 4, 23, 59, 0).unwrap();
        both(cx, |language, cx| {
            let expected = match language {
                Language::Spanish => "04/03/2026",
                Language::English => "2026-03-04",
            };
            assert_eq!(date(day.timestamp(), cx), expected);
        });
    }

    #[gpui_kit::test]
    fn date_of_unknown_timestamps_is_a_dash(cx: &mut TestAppContext) {
        both(cx, |_, cx| {
            assert_eq!(date(0, cx), "—");
            assert_eq!(date(-86_400, cx), "—");
            assert_eq!(date(i64::MAX, cx), "—", "fuera de rango no debe fallar");
        });
    }

    #[gpui_kit::test]
    fn relative_date_of_unknown_or_recent_timestamps(cx: &mut TestAppContext) {
        both(cx, |_, cx| {
            assert_eq!(relative_date(0, cx), "—");
            assert_eq!(relative_date(-1, cx), "—");
            let now = Local::now().timestamp();
            assert_eq!(relative_date(now - 5, cx), t("date-now", cx));
            // Una fecha futura (reloj desajustado) no debe fallar.
            assert_eq!(relative_date(now + 3600, cx), t("date-now", cx));
        });
    }

    #[gpui_kit::test]
    fn category_names_are_translated_and_distinct(cx: &mut TestAppContext) {
        both(cx, |_, cx| {
            let names: Vec<_> = Category::ALL.iter().map(|c| category(*c, cx)).collect();
            for name in &names {
                assert!(!name.starts_with("cat-"), "clave sin traducir: {name}");
            }
            let unique: std::collections::HashSet<_> = names.iter().collect();
            assert_eq!(unique.len(), Category::ALL.len());
        });
    }

    #[test]
    fn group_inserts_the_separator_every_three_digits() {
        assert_eq!(group(0, '.'), "0");
        assert_eq!(group(100, '.'), "100");
        assert_eq!(group(1000, '.'), "1.000");
        assert_eq!(group(12_345, ','), "12,345");
        assert_eq!(group(u64::MAX, ','), "18,446,744,073,709,551,615");
    }

    #[test]
    fn fraction_handles_zero_total_and_clamps_to_one() {
        assert_eq!(fraction(5, 0), 0.);
        assert_eq!(fraction(0, 0), 0.);
        assert_eq!(fraction(1, 4), 0.25);
        assert_eq!(fraction(10, 5), 1.);
        assert_eq!(fraction(0, 10), 0.);
    }

    #[test]
    fn percent_rounds_and_flags_tiny_non_zero_values() {
        assert_eq!(percent(0.), "0 %");
        assert_eq!(percent(0.43), "43 %");
        assert_eq!(percent(1.), "100 %");
        assert_eq!(percent(0.001), "<1 %");
        assert_eq!(percent(0.0049), "<1 %");
    }

    #[test]
    fn percent_never_shows_zero_for_a_non_zero_fraction() {
        for fraction in [0.00501_f32, 0.0051, 0.0099] {
            assert_ne!(percent(fraction), "0 %", "{fraction}");
        }
    }

    #[test]
    fn duration_uses_minutes_and_seconds_until_an_hour() {
        for (seconds, expected) in [
            (0, "00:00"),
            (42, "00:42"),
            (59 * 60 + 59, "59:59"),
            (3600, "1:00:00"),
            (3723, "1:02:03"),
            (100 * 3600, "100:00:00"),
        ] {
            assert_eq!(duration(Duration::from_secs(seconds)), expected);
        }
        assert_eq!(duration(Duration::from_millis(1999)), "00:01");
    }

    #[test]
    fn relative_picks_the_unit_at_every_boundary() {
        const DAY: i64 = 86_400;
        for (seconds, expected) in [
            (-100, ("date-now", 0)),
            (59, ("date-now", 0)),
            (60, ("date-minutes", 1)),
            (3599, ("date-minutes", 59)),
            (3600, ("date-hours", 1)),
            (DAY - 1, ("date-hours", 23)),
            (DAY, ("date-days", 1)),
            (13 * DAY, ("date-days", 13)),
            (14 * DAY, ("date-weeks", 2)),
            (59 * DAY, ("date-weeks", 8)),
            (60 * DAY, ("date-months", 2)),
            (364 * DAY, ("date-months", 12)),
            (365 * DAY, ("date-years", 1)),
            (800 * DAY, ("date-years", 2)),
        ] {
            assert_eq!(relative(seconds), expected, "{seconds} s");
        }
    }

    #[test]
    fn path_abbreviates_only_the_home_folder() {
        let home = Path::new("/home/ana");
        assert_eq!(path(Path::new("/home/ana"), home), "~");
        assert_eq!(
            path(Path::new("/home/ana/docs/a.txt"), home),
            Path::new("~").join("docs/a.txt").display().to_string()
        );
        // Un prefijo de texto que no es una carpeta del home no se abrevia.
        assert_eq!(path(Path::new("/home/anabel/x"), home), "/home/anabel/x");
        assert_eq!(path(Path::new("/tmp/x"), home), "/tmp/x");
    }

    #[gpui_kit::test]
    fn size_delta_carries_the_sign(cx: &mut TestAppContext) {
        both(cx, |language, cx| {
            let one_and_half = size(1536, cx);
            assert_eq!(size_delta(1536, cx), format!("+{one_and_half}"));
            assert_eq!(size_delta(-1536, cx), format!("\u{2212}{one_and_half}"));
            assert_eq!(size_delta(0, cx), "0 B");
            let expected = match language {
                Language::Spanish => "+1,5 KiB",
                Language::English => "+1.5 KiB",
            };
            assert_eq!(size_delta(1536, cx), expected);
            assert_eq!(size_delta(i64::MIN, cx).chars().next(), Some('\u{2212}'));
        });
    }
}
