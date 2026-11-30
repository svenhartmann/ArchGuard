//! Deep chains in `.sql` files must not overflow the stack (E5, E11). An overflow aborts the
//! process, so the parent test re-runs this binary as a child and checks its exit status.
use archguard_engine::analyze_services;
#[path = "support/service_support.rs"]
mod support;
use std::process::Command;
use support::*;

const DEPTH: usize = 100_000;

fn chain_file(kind: &str) -> String {
    match kind {
        "ctas" => format!("CREATE TABLE t AS SELECT 1{};\n", "+1".repeat(DEPTH)),
        "proc" => format!(
            "CREATE PROCEDURE p AS BEGIN SELECT 1{} END;\n",
            " AND 1".repeat(DEPTH)
        ),
        _ => {
            let cols: String = (0..5_000).map(|i| format!("c{i} int, ")).collect();
            format!("CREATE TABLE wide ({cols} last int);\n")
        }
    }
}

/// Child side: reads one generated file on a thread with a 2 MB stack.
#[test]
fn child_reads_one_file() {
    let Ok(kind) = std::env::var("SQL_DEEP_CHAINS_KIND") else {
        return;
    };
    std::thread::Builder::new()
        .stack_size(2 << 20)
        .spawn(move || {
            let dir = tempfile::tempdir().unwrap();
            put(dir.path(), "a/db/x.sql", &chain_file(&kind));
            put(
                dir.path(),
                "compose.yaml",
                "services:\n  a:\n    build: ./a\n    environment:\n      DATABASE_URL: sqlserver://u:p@db:1433/shop\n  db:\n    image: mcr.microsoft.com/mssql/server:2022\n",
            );
            let report = analyze_services(dir.path()).unwrap();
            let want: &[&str] = match kind.as_str() {
                "ctas" => &["t"],
                "proc" => &[],
                _ => &["wide"],
            };
            assert_eq!(tables(&report, "compose.yaml::a"), want);
            let note = report
                .diagnostics
                .iter()
                .find(|d| d.file == "a/db/x.sql")
                .map(|d| d.message.clone());
            if kind == "wide" {
                let m = note.expect("diagnostic for the capped statement");
                assert!(m.contains("more than") && m.contains("columns"), "{m}");
            } else if kind == "ctas" {
                assert!(note.is_some(), "no diagnostic");
            }
            println!("CHILD-OK");
        })
        .unwrap()
        .join()
        .unwrap();
}

fn run_child(kind: &str) {
    let out = Command::new(std::env::current_exe().unwrap())
        .args(["child_reads_one_file", "--exact", "--nocapture"])
        .env("SQL_DEEP_CHAINS_KIND", kind)
        .output()
        .unwrap();
    let text =
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{kind}: {:?}\n{text}", out.status);
    assert!(text.contains("CHILD-OK"), "{kind}: {text}");
}

#[test]
fn deep_left_chain_in_create_table_as_select_is_a_diagnostic() {
    run_child("ctas");
}

#[test]
fn deep_chain_in_a_procedure_body_does_not_abort() {
    run_child("proc");
}

#[test]
fn two_thousand_columns_are_still_read() {
    let dir = pg_site(&[]);
    let cols: String = (0..2_000).map(|i| format!("c{i} int, ")).collect();
    put(
        dir.path(),
        "a/db/x.sql",
        &format!("CREATE TABLE wide ({cols} last int);\n"),
    );
    let report = analyze_services(dir.path()).unwrap();
    let t = report
        .datastores
        .tables
        .iter()
        .find(|t| t.name == "wide")
        .unwrap();
    assert_eq!(t.columns.len(), 2_001);
    assert!(
        report.diagnostics.iter().all(|d| d.file != "a/db/x.sql"),
        "{:?}",
        report.diagnostics
    );
}

#[test]
fn a_statement_over_the_token_cap_keeps_its_table_and_says_columns_were_not_read() {
    run_child("wide");
}
