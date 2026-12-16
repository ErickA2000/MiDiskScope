//! Informes para exportar (MEJORAS E7): el mismo JSON que la CLI, o CSV.

use chrono::Local;
use midiskscope_cleaner::{analyses_csv, analyses_json, outcome_csv, outcome_json};
use midiskscope_scanner::ScanReport;

use super::AppState;

/// Elementos como máximo en cada lista del informe de un escaneo.
pub const EXPORT_TOP: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    Json,
    Csv,
}

impl ExportFormat {
    pub const ALL: [Self; 2] = [Self::Json, Self::Csv];

    pub fn extension(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Csv => "csv",
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::Json => "export-json",
            Self::Csv => "export-csv",
        }
    }
}

/// Un informe listo para guardar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Export {
    /// Nombre de archivo propuesto.
    pub name: String,
    pub contents: String,
}

impl Export {
    fn new(kind: &str, format: ExportFormat, json: serde_json::Value, csv: String) -> Self {
        let stamp = Local::now().format("%Y%m%d-%H%M");
        Self {
            name: format!("midiskscope-{kind}-{stamp}.{}", format.extension()),
            contents: match format {
                ExportFormat::Json => format!("{json:#}\n"),
                ExportFormat::Csv => csv,
            },
        }
    }
}

impl AppState {
    /// El escaneo terminado (o cancelado) en curso. `None` si no hay o aún está en marcha.
    pub fn scan_export(&self, format: ExportFormat) -> Option<Export> {
        let scan = self.scan.as_ref().filter(|scan| !scan.is_running())?;
        if scan.subscan.is_some() {
            return None;
        }
        let tree = scan.tree.read();
        let report = ScanReport::new(&tree, &scan.progress, &scan.insights, EXPORT_TOP);
        Some(Export::new("scan", format, report.json(), report.csv()))
    }

    /// El resultado de la última limpieza si se está mostrando; si no, el análisis de las reglas.
    pub fn clean_export(&self, format: ExportFormat) -> Option<Export> {
        let clean = &self.clean;
        if clean.running.is_some() || clean.analyzing.is_some() {
            return None;
        }
        if let Some(result) = &clean.result {
            let (outcome, mode) = (&result.outcome, result.mode);
            return Some(Export::new(
                "cleanup",
                format,
                outcome_json(outcome, mode),
                outcome_csv(outcome, mode),
            ));
        }
        let analysis = clean.analysis.as_ref()?;
        let analyses = || analysis.iter().map(|a| a.as_ref());
        Some(Export::new(
            "cleanup-analysis",
            format,
            analyses_json(analyses()),
            analyses_csv(analyses()),
        ))
    }
}

#[cfg(test)]
mod tests;
