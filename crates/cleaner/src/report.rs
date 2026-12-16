//! Informes de la limpieza por reglas en JSON y CSV: el análisis (lo mismo que
//! `midiskscope-cli clean list --json`) y el resultado de una limpieza (`clean run --json`).
//! La app los usa para exportar (MEJORAS E7).

use midiskscope_core::csv;
use serde_json::{json, Value};

use crate::analyze::RuleAnalysis;
use crate::clean::{CleanOutcome, Reason};
use crate::delete::DeleteMode;
use crate::rules::Risk;

/// Nombre estable del riesgo, siempre en inglés.
pub fn risk_id(risk: Risk) -> &'static str {
    match risk {
        Risk::Low => "low",
        Risk::Medium => "medium",
        Risk::High => "high",
    }
}

fn mode_id(mode: DeleteMode) -> &'static str {
    match mode {
        DeleteMode::ToTrash => "trash",
        DeleteMode::Permanent => "permanent",
    }
}

/// Nombre estable del motivo y su detalle (la aplicación abierta o el error).
fn reason_parts(reason: &Reason) -> (&'static str, &str) {
    match reason {
        Reason::InUse => ("in_use", ""),
        Reason::PermissionDenied => ("permission_denied", ""),
        Reason::Cancelled => ("cancelled", ""),
        Reason::AppOpen(app) => ("app_open", app),
        Reason::Protected => ("protected", ""),
        Reason::NoHelper => ("no_helper", ""),
        Reason::Error(message) => ("error", message),
    }
}

/// Una regla analizada.
pub fn analysis_json(analysis: &RuleAnalysis) -> Value {
    json!({
        "id": analysis.rule.id,
        "risk": risk_id(analysis.rule.risk),
        "size": analysis.size(),
        "files": analysis.files(),
        "selected": analysis.rule.selected,
        "admin": analysis.rule.admin.is_some(),
        "permanent_only": analysis.rule.is_permanent_only(),
        "open_app": analysis.open_app,
        "unknown": analysis.is_unknown,
    })
}

/// Todas las reglas analizadas, en una lista.
pub fn analyses_json<'a>(analyses: impl IntoIterator<Item = &'a RuleAnalysis>) -> Value {
    Value::Array(analyses.into_iter().map(analysis_json).collect())
}

/// Una fila por regla, con las mismas columnas que el JSON.
pub fn analyses_csv<'a>(analyses: impl IntoIterator<Item = &'a RuleAnalysis>) -> String {
    let mut text = csv::row(&[
        "id",
        "risk",
        "size",
        "files",
        "selected",
        "admin",
        "permanent_only",
        "open_app",
        "unknown",
    ]);
    for analysis in analyses {
        text.push_str(&csv::row(&[
            analysis.rule.id.clone(),
            risk_id(analysis.rule.risk).to_owned(),
            analysis.size().to_string(),
            analysis.files().to_string(),
            analysis.rule.selected.to_string(),
            analysis.rule.admin.is_some().to_string(),
            analysis.rule.is_permanent_only().to_string(),
            analysis.open_app.clone().unwrap_or_default(),
            analysis.is_unknown.to_string(),
        ]));
    }
    text
}

/// El resultado de una limpieza: lo liberado, cómo, y lo que se saltó o falló.
pub fn outcome_json(outcome: &CleanOutcome, mode: DeleteMode) -> Value {
    json!({
        "freed": outcome.size,
        "mode": mode_id(mode),
        "removed": outcome.removed.len(),
        "skipped": outcome.count(false),
        "errors": outcome.count(true),
        "incidents": outcome.incidents.iter().map(|incident| {
            let (reason, detail) = reason_parts(&incident.reason);
            json!({
                "rule": incident.rule,
                "reason": reason,
                "detail": detail,
                "error": incident.reason.is_error(),
                "path": incident.path,
                "count": incident.count,
            })
        }).collect::<Vec<_>>(),
    })
}

/// La primera fila (`rule` = `total`) lleva lo liberado y el modo; después, una por incidencia.
pub fn outcome_csv(outcome: &CleanOutcome, mode: DeleteMode) -> String {
    let mut text = csv::row(&["rule", "reason", "detail", "path", "count", "size"]);
    text.push_str(&csv::row(&[
        "total".to_owned(),
        mode_id(mode).to_owned(),
        String::new(),
        String::new(),
        outcome.removed.len().to_string(),
        outcome.size.to_string(),
    ]));
    for incident in &outcome.incidents {
        let (reason, detail) = reason_parts(&incident.reason);
        let path = incident.path.as_ref();
        text.push_str(&csv::row(&[
            incident.rule.clone(),
            reason.to_owned(),
            detail.to_owned(),
            path.map(|p| p.display().to_string()).unwrap_or_default(),
            incident.count.to_string(),
            String::new(),
        ]));
    }
    text
}
