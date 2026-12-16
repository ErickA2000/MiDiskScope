//! Tablas, tamaños y la pregunta de confirmación.

use std::io::{self, BufRead, IsTerminal as _, Write};

use midiskscope_core::ByteSize;

use crate::text;

/// `1.4 GiB`, `340 MiB`, `512 B` (con coma decimal en español).
pub fn size(bytes: u64) -> String {
    ByteSize(bytes).format(text::decimal_separator())
}

/// Columnas de una tabla: las que van con `true` se alinean a la derecha.
pub struct Table {
    header: Vec<(String, bool)>,
    rows: Vec<Vec<String>>,
}

impl Table {
    /// `header` lleva la clave de cada columna (`col-size`…); sin texto, se muestra tal cual.
    pub fn new(header: &[(&str, bool)]) -> Self {
        Self {
            header: header
                .iter()
                .map(|&(key, right)| (text::t(key), right))
                .collect(),
            rows: Vec::new(),
        }
    }

    pub fn row(&mut self, cells: Vec<String>) {
        debug_assert_eq!(cells.len(), self.header.len());
        self.rows.push(cells);
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// La tabla en texto, sin espacios al final de las líneas.
    pub fn render(&self) -> String {
        let header: Vec<String> = self.header.iter().map(|(h, _)| h.clone()).collect();
        let lines = std::iter::once(&header).chain(&self.rows);
        let widths: Vec<usize> = (0..self.header.len())
            .map(|i| {
                let cells = std::iter::once(&header).chain(&self.rows);
                cells.map(|row| row[i].chars().count()).max().unwrap_or(0)
            })
            .collect();
        let mut text = String::new();
        for row in lines {
            let cells = row.iter().zip(&widths).zip(&self.header);
            let line: Vec<String> = cells
                .map(|((cell, &width), &(_, right))| {
                    if right {
                        format!("{cell:>width$}")
                    } else {
                        format!("{cell:<width$}")
                    }
                })
                .collect();
            text.push_str(line.join("  ").trim_end());
            text.push('\n');
        }
        text
    }
}

/// Hace `question` y espera «y» o «yes» (en español, también «s» o «sí»). Cualquier otra
/// respuesta, o ninguna, es «no».
pub fn confirm(question: &str, input: &mut impl BufRead, output: &mut impl Write) -> bool {
    let _ = write!(output, "{question} {} ", text::t("confirm-suffix"));
    let _ = output.flush();
    let spanish = text::decimal_separator() == ',';
    read_answer(input, spanish)
}

/// Lee la respuesta; `spanish` añade «s» y «sí» como afirmativas.
fn read_answer(input: &mut impl BufRead, spanish: bool) -> bool {
    let mut answer = String::new();
    if input.read_line(&mut answer).is_err() {
        return false;
    }
    match answer.trim().to_lowercase().as_str() {
        "y" | "yes" => true,
        "s" | "si" | "sí" => spanish,
        _ => false,
    }
}

/// Pregunta en la terminal, salvo con `--yes`. Sin terminal y sin `--yes` no se borra nada.
pub fn confirm_deletion(question: &str, yes: bool) -> crate::Result<bool> {
    if yes {
        return Ok(true);
    }
    if !io::stdin().is_terminal() {
        return Err(crate::Failure(text::t("not-terminal")));
    }
    Ok(confirm(
        question,
        &mut io::stdin().lock(),
        &mut io::stderr(),
    ))
}

/// Progreso en la misma línea de stderr, solo si es una terminal.
pub fn progress(text: &str) {
    let mut stderr = io::stderr();
    if stderr.is_terminal() {
        let _ = write!(stderr, "\r\x1b[2K{text}");
        let _ = stderr.flush();
    }
}

/// Borra la línea de progreso.
pub fn progress_done() {
    progress("");
}

/// Días enteros entre `then` y `now` (segundos desde 1970).
pub fn days_ago(then: i64, now: i64) -> i64 {
    (now - then).max(0) / 86_400
}

pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_align_columns_and_trim_trailing_spaces() {
        let mut table = Table::new(&[("NAME", false), ("SIZE", true), ("NOTE", false)]);
        table.row(vec!["a".into(), "1 B".into(), String::new()]);
        table.row(vec!["longer".into(), "1.5 KiB".into(), "x".into()]);
        assert_eq!(
            table.render(),
            "NAME       SIZE  NOTE\n\
             a           1 B\n\
             longer  1.5 KiB  x\n"
        );
    }

    #[test]
    fn only_an_explicit_yes_confirms() {
        let ask = |answer: &str| {
            let mut output = Vec::new();
            let yes = confirm("Delete?", &mut answer.as_bytes(), &mut output);
            assert_eq!(String::from_utf8(output).unwrap(), "Delete? [y/N] ");
            yes
        };
        assert!(ask("y\n"));
        assert!(ask(" YES \n"));
        assert!(!ask("\n"));
        assert!(!ask("n\n"));
        assert!(!ask("sí\n"));
        assert!(!ask(""));
    }

    #[test]
    fn spanish_also_accepts_s_and_si() {
        let ask = |answer: &str, spanish| read_answer(&mut answer.as_bytes(), spanish);
        for yes in ["s\n", "sí\n", "SI\n", " Sí \n", "y\n", "yes\n"] {
            assert!(ask(yes, true), "{yes:?}");
        }
        for no in ["n\n", "no\n", "\n", "", "ss\n"] {
            assert!(!ask(no, true), "{no:?}");
        }
        for yes in ["s\n", "sí\n", "si\n"] {
            assert!(!ask(yes, false), "{yes:?} no vale en inglés");
        }
    }

    #[test]
    fn sizes_and_days() {
        assert_eq!(size(512), "512 B");
        assert_eq!(size(1536), "1.5 KiB");
        assert_eq!(days_ago(0, 86_400 * 3 + 5), 3);
        assert_eq!(days_ago(100, 0), 0);
    }
}
