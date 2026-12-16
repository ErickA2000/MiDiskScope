//! `clean`: las reglas de limpieza de la vista Limpieza, desde la terminal.

use std::time::SystemTime;

use clap::{Args, Subcommand};
use midiskscope_cleaner::{
    analyze, clean, elevate, preview_rules, rules_for_this_system, AdminTask, CleanOutcome,
    DeleteMode, Elevation, Places, Risk, RuleAnalysis,
};
use midiskscope_core::{CancelToken, ProtectedPaths};
use serde_json::{json, Value};

use crate::output::{self, size, Table};
use crate::text::{t, tr};
use crate::{Common, Deletion};

#[derive(Subcommand, Debug)]
pub enum CleanCommand {
    /// Show what each rule would free, without deleting anything.
    List(Common),
    /// Clean the given rules (default: the ones selected by default).
    Run(RunArgs),
}

#[derive(Args, Debug)]
pub struct RunArgs {
    /// Rule ids, as shown by `clean list`.
    pub rules: Vec<String>,
    /// Clean every rule that has something to free.
    #[arg(long, conflicts_with = "rules")]
    pub all: bool,
    /// Also run the rules that need administrator permissions (asks for them once).
    #[arg(long)]
    pub admin: bool,
    #[command(flatten)]
    pub deletion: Deletion,
}

pub fn run(command: &CleanCommand, cancel: &CancelToken) -> crate::Result {
    output::progress(&t("clean-analyzing"));
    let places = Places::for_this_system();
    let analyses = analyze(&rules_for_this_system(), &places, SystemTime::now(), cancel);
    output::progress_done();
    if cancel.is_cancelled() {
        // El análisis quedó a medias: ni se lista ni se limpia con él.
        return Err(crate::Failure::cancelled());
    }
    match command {
        CleanCommand::List(common) if common.json => {
            println!(
                "{:#}",
                Value::Array(analyses.iter().map(rule_json).collect())
            );
        }
        CleanCommand::List(_) => print!("{}", list(&analyses)),
        CleanCommand::Run(args) => run_rules(args, &analyses, &places, cancel)?,
    }
    Ok(())
}

/// Para el JSON: siempre en inglés.
fn risk(risk: Risk) -> &'static str {
    match risk {
        Risk::Low => "low",
        Risk::Medium => "medium",
        Risk::High => "high",
    }
}

/// Por qué una regla no se puede ejecutar ahora, o si necesita algo.
fn note(analysis: &RuleAnalysis) -> String {
    if let Some(app) = &analysis.open_app {
        tr("note-close-app", [("app", app.as_str().into())])
    } else if analysis.is_unknown {
        t("note-unknown")
    } else if analysis.rule.admin.is_some() {
        t("note-admin")
    } else if analysis.rule.is_permanent_only() {
        t("note-permanent")
    } else {
        String::new()
    }
}

pub fn list(analyses: &[RuleAnalysis]) -> String {
    let mut table = Table::new(&[
        ("col-rule", false),
        ("col-risk", false),
        ("col-size", true),
        ("col-files", true),
        ("col-default", false),
        ("col-note", false),
    ]);
    for analysis in analyses {
        table.row(vec![
            analysis.rule.id.clone(),
            t(&format!("risk-{}", risk(analysis.rule.risk))),
            size(analysis.size()),
            analysis.files().to_string(),
            if analysis.rule.selected {
                t("default-yes")
            } else {
                String::new()
            },
            note(analysis),
        ]);
    }
    let total: u64 = analyses.iter().map(RuleAnalysis::size).sum();
    let total = tr("clean-total", [("size", size(total).into())]);
    format!("{}\n{total}\n", table.render())
}

fn rule_json(analysis: &RuleAnalysis) -> Value {
    json!({
        "id": analysis.rule.id,
        "risk": risk(analysis.rule.risk),
        "size": analysis.size(),
        "files": analysis.files(),
        "selected": analysis.rule.selected,
        "admin": analysis.rule.admin.is_some(),
        "permanent_only": analysis.rule.is_permanent_only(),
        "open_app": analysis.open_app,
        "unknown": analysis.is_unknown,
    })
}

/// Las reglas que se van a ejecutar. Error si se pidió una que no existe en este equipo.
pub fn choose<'a>(
    args: &RunArgs,
    analyses: &'a [RuleAnalysis],
) -> crate::Result<Vec<&'a RuleAnalysis>> {
    if let Some(unknown) =
        (args.rules.iter()).find(|id| !analyses.iter().any(|a| &a.rule.id == *id))
    {
        return Err(crate::Failure(tr(
            "clean-unknown-rule",
            [("rule", unknown.as_str().into())],
        )));
    }
    let wanted = |analysis: &RuleAnalysis| {
        if !args.rules.is_empty() {
            args.rules.contains(&analysis.rule.id)
        } else {
            args.all || analysis.rule.selected
        }
    };
    Ok(analyses
        .iter()
        .filter(|a| wanted(a) && a.is_selectable())
        .filter(|a| args.admin || a.rule.admin.is_none())
        .collect())
}

fn run_rules(
    args: &RunArgs,
    analyses: &[RuleAnalysis],
    places: &Places,
    cancel: &CancelToken,
) -> crate::Result {
    for analysis in analyses.iter().filter(|a| args.rules.contains(&a.rule.id)) {
        if let Some(app) = &analysis.open_app {
            let (rule, app) = (analysis.rule.id.as_str(), app.as_str());
            let args = [("rule", rule.into()), ("app", app.into())];
            eprintln!("{}", tr("clean-skipped-app", args));
        } else if analysis.rule.admin.is_some() && !args.admin {
            let rule = analysis.rule.id.as_str();
            eprintln!("{}", tr("clean-skipped-admin", [("rule", rule.into())]));
        }
    }
    let chosen = choose(args, analyses)?;
    let mode = if args.deletion.permanent {
        DeleteMode::Permanent
    } else {
        DeleteMode::ToTrash
    };
    let protected = ProtectedPaths::for_this_system();
    let plan = preview_rules(&chosen, mode, &protected);
    if !plan.excluded.is_empty() {
        let n = plan.excluded.len();
        eprintln!("{}", tr("protected-skipped", [("n", n.into())]));
    }
    let admin: Vec<_> = chosen.iter().filter(|a| a.rule.admin.is_some()).collect();
    if plan.items.is_empty() && admin.is_empty() {
        println!("{}", t("clean-nothing"));
        return Ok(());
    }
    let ids: Vec<&str> = chosen.iter().map(|a| a.rule.id.as_str()).collect();
    println!("{}", tr("clean-rules", [("rules", ids.join(", ").into())]));
    let key = match mode {
        DeleteMode::ToTrash => "clean-ask-trash",
        DeleteMode::Permanent => "clean-ask-permanent",
    };
    let question = tr(
        key,
        [
            ("n", plan.items.len().into()),
            ("size", size(plan.total_size()).into()),
        ],
    );
    if !output::confirm_deletion(&question, args.deletion.yes)? || cancel.is_cancelled() {
        println!("{}", t("cancelled"));
        return Ok(());
    }
    let elevate: &dyn Fn(&[AdminTask]) -> Elevation = &elevate;
    let outcome = clean(
        &chosen,
        mode,
        places,
        &protected,
        cancel,
        elevate,
        &mut |progress| {
            output::progress(&format!(
                "{}/{} · {}",
                progress.done,
                progress.total,
                size(progress.size)
            ))
        },
    );
    output::progress_done();
    print!("{}", summary(&outcome));
    if cancel.is_cancelled() {
        return Err(crate::Failure::cancelled());
    }
    Ok(())
}

pub fn summary(outcome: &CleanOutcome) -> String {
    let mut text = tr("clean-freed", [("size", size(outcome.size).into())]);
    text.push('\n');
    for incident in &outcome.incidents {
        let path = (incident.path.as_ref()).map_or(String::new(), |p| format!(" {}", p.display()));
        text.push_str(&format!(
            "{}: {:?} ×{}{path}\n",
            incident.rule, incident.reason, incident.count
        ));
    }
    text
}

#[cfg(test)]
#[path = "clean_tests.rs"]
mod tests;
