//! Informes JSON/CSV de la limpieza (E7) y carpetas `{config}` / `{app_data}` (E3).

mod common;

use std::path::PathBuf;

use midiskscope_cleaner::{
    analyses_csv, analyses_json, outcome_csv, outcome_json, risk_id, CleanOutcome, DeleteMode,
    Incident, Reason, Risk,
};
use tempfile::TempDir;

use common::*;

fn rule_in(place: &str) -> String {
    format!(
        "[[rule]]\nid = \"r\"\nrisk = \"medium\"\nselected = true\n\n\
         [[rule.target]]\npath = \"{{{place}}}/Tool/cache\"\n"
    )
}

#[test]
fn config_and_app_data_resolve_inside_the_home() {
    let home = TempDir::new().unwrap();
    write(home.path().join(".config/Tool/cache/a"), 7);
    write(home.path().join("AppData/Roaming/Tool/cache/b"), 11);
    let config = analyze_now(&rule_in("config"), &home);
    assert_eq!(config.len(), 1);
    assert_eq!(config[0].size(), 7);
    let roaming = analyze_now(&rule_in("app_data"), &home);
    assert_eq!(roaming.len(), 1);
    assert_eq!(roaming[0].size(), 11);
}

#[test]
fn config_and_app_data_do_not_apply_when_the_folder_is_missing() {
    let home = TempDir::new().unwrap();
    assert!(analyze_now(&rule_in("config"), &home).is_empty());
    assert!(analyze_now(&rule_in("app_data"), &home).is_empty());
}

#[test]
fn risk_ids_are_stable_english_names() {
    assert_eq!(risk_id(Risk::Low), "low");
    assert_eq!(risk_id(Risk::Medium), "medium");
    assert_eq!(risk_id(Risk::High), "high");
}

fn analyzed() -> Vec<midiskscope_cleaner::RuleAnalysis> {
    let home = home();
    write(cache(&home).join("a.txt"), 5);
    write(cache(&home).join("dir/b"), 3);
    analyze_now(APP_RULE, &home)
}

#[test]
fn analyses_json_has_one_entry_per_rule_with_all_fields() {
    let analyses = analyzed();
    let json = analyses_json(&analyses);
    let list = json.as_array().unwrap();
    assert_eq!(list.len(), 1);
    let rule = &list[0];
    assert_eq!(rule["id"], "app");
    assert_eq!(rule["risk"], "low");
    assert_eq!(rule["size"], 8);
    assert_eq!(rule["files"], 2);
    assert_eq!(rule["selected"], true);
    assert_eq!(rule["admin"], false);
    assert_eq!(rule["permanent_only"], false);
    assert!(rule["open_app"].is_null());
    assert_eq!(rule["unknown"], false);
}

#[test]
fn analyses_csv_has_header_and_one_row_per_rule() {
    let analyses = analyzed();
    let csv = analyses_csv(&analyses);
    let lines: Vec<_> = csv.split("\r\n").collect();
    assert_eq!(
        lines[0],
        "id,risk,size,files,selected,admin,permanent_only,open_app,unknown"
    );
    assert_eq!(lines[1], "app,low,8,2,true,false,false,,false");
    assert_eq!(lines[2], "");
    assert_eq!(analyses_csv(&[]), format!("{}\r\n", lines[0]));
    assert_eq!(analyses_json(&[]).as_array().unwrap().len(), 0);
}

fn incident(rule: &str, reason: Reason, path: Option<&str>, count: usize) -> Incident {
    Incident {
        rule: rule.to_owned(),
        reason,
        path: path.map(PathBuf::from),
        count,
    }
}

fn outcome() -> CleanOutcome {
    CleanOutcome {
        size: 1234,
        removed: vec![PathBuf::from("/a"), PathBuf::from("/b")],
        incidents: vec![
            incident("r1", Reason::InUse, Some("/x/y"), 2),
            incident("r1", Reason::PermissionDenied, None, 1),
            incident("r2", Reason::Cancelled, None, 3),
            incident("r2", Reason::AppOpen("Firefox".into()), None, 1),
            incident("r3", Reason::Protected, Some("/p"), 1),
            incident("r3", Reason::NoHelper, None, 4),
            incident("r4", Reason::Error("boom, \"bad\"".into()), Some("/e"), 5),
        ],
    }
}

#[test]
fn outcome_json_counts_skips_and_errors_apart() {
    let json = outcome_json(&outcome(), DeleteMode::ToTrash);
    assert_eq!(json["freed"], 1234);
    assert_eq!(json["mode"], "trash");
    assert_eq!(json["removed"], 2);
    // Saltos: 2 + 1 + 3 + 1 + 1; errores: NoHelper 4 + Error 5.
    assert_eq!(json["skipped"], 8);
    assert_eq!(json["errors"], 9);
    assert_eq!(
        outcome_json(&outcome(), DeleteMode::Permanent)["mode"],
        "permanent"
    );
}

#[test]
fn outcome_json_uses_stable_reason_ids_with_detail() {
    let json = outcome_json(&outcome(), DeleteMode::Permanent);
    let incidents = json["incidents"].as_array().unwrap();
    let reasons: Vec<_> = incidents
        .iter()
        .map(|i| i["reason"].as_str().unwrap())
        .collect();
    assert_eq!(
        reasons,
        [
            "in_use",
            "permission_denied",
            "cancelled",
            "app_open",
            "protected",
            "no_helper",
            "error"
        ]
    );
    assert_eq!(incidents[3]["detail"], "Firefox");
    assert_eq!(incidents[6]["detail"], "boom, \"bad\"");
    assert_eq!(incidents[0]["detail"], "");
    assert_eq!(incidents[0]["error"], false);
    assert_eq!(incidents[5]["error"], true);
    assert_eq!(incidents[0]["path"], "/x/y");
    assert!(incidents[1]["path"].is_null());
    assert_eq!(incidents[6]["count"], 5);
}

#[test]
fn outcome_csv_starts_with_the_total_row_and_quotes_details() {
    let csv = outcome_csv(&outcome(), DeleteMode::ToTrash);
    let lines: Vec<_> = csv.split("\r\n").collect();
    assert_eq!(lines[0], "rule,reason,detail,path,count,size");
    assert_eq!(lines[1], "total,trash,,,2,1234");
    assert_eq!(lines[2], "r1,in_use,,/x/y,2,");
    assert_eq!(lines[3], "r1,permission_denied,,,1,");
    assert_eq!(lines[5], "r2,app_open,Firefox,,1,");
    assert_eq!(lines[8], "r4,error,\"boom, \"\"bad\"\"\",/e,5,");
    assert_eq!(lines.len(), 10);
}

#[test]
fn an_empty_outcome_has_only_the_total_row() {
    let csv = outcome_csv(&CleanOutcome::default(), DeleteMode::Permanent);
    assert_eq!(
        csv,
        "rule,reason,detail,path,count,size\r\ntotal,permanent,,,0,0\r\n"
    );
    let json = outcome_json(&CleanOutcome::default(), DeleteMode::Permanent);
    assert_eq!(json["incidents"].as_array().unwrap().len(), 0);
    assert_eq!(
        (json["skipped"].clone(), json["errors"].clone()),
        (0.into(), 0.into())
    );
}
