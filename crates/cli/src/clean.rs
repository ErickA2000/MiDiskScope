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
    output::progress("Analyzing…");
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
        format!("close {app} first")
    } else if analysis.is_unknown {
        "size unknown".into()
    } else if analysis.rule.admin.is_some() {
        "needs admin".into()
    } else if analysis.rule.is_permanent_only() {
        "permanent only".into()
    } else {
        String::new()
    }
}

pub fn list(analyses: &[RuleAnalysis]) -> String {
    let mut table = Table::new(&[
        ("RULE", false),
        ("RISK", false),
        ("SIZE", true),
        ("FILES", true),
        ("DEFAULT", false),
        ("NOTE", false),
    ]);
    for analysis in analyses {
        table.row(vec![
            analysis.rule.id.clone(),
            risk(analysis.rule.risk).into(),
            size(analysis.size()),
            analysis.files().to_string(),
            if analysis.rule.selected { "yes" } else { "" }.into(),
            note(analysis),
        ]);
    }
    let total: u64 = analyses.iter().map(RuleAnalysis::size).sum();
    format!("{}\nTotal: {}\n", table.render(), size(total))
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
        return Err(format!("unknown rule `{unknown}` (see `clean list`)").into());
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
            eprintln!("{}: skipped, close {app} first", analysis.rule.id);
        } else if analysis.rule.admin.is_some() && !args.admin {
            eprintln!("{}: skipped, needs --admin", analysis.rule.id);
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
        eprintln!("{} protected items skipped", plan.excluded.len());
    }
    let admin: Vec<_> = chosen.iter().filter(|a| a.rule.admin.is_some()).collect();
    if plan.items.is_empty() && admin.is_empty() {
        println!("Nothing to clean.");
        return Ok(());
    }
    let ids: Vec<&str> = chosen.iter().map(|a| a.rule.id.as_str()).collect();
    println!("Rules: {}", ids.join(", "));
    let how = match mode {
        DeleteMode::ToTrash => "Move to the trash",
        DeleteMode::Permanent => "Delete permanently",
    };
    let question = format!(
        "{how} {} items ({})?",
        plan.items.len(),
        size(plan.total_size())
    );
    if !output::confirm_deletion(&question, args.deletion.yes)? || cancel.is_cancelled() {
        println!("Cancelled.");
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
    let mut text = format!("Freed {}.\n", size(outcome.size));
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
