// Unit tests of the liquibase reader (ticket 10): hostile input and growth.
use super::liquibase::read;
use super::sql_ddl::{Mention, Note};
use std::time::Instant;

fn run(file: &str, text: &str) -> (Vec<Mention>, Vec<(String, Note)>) {
    let (mut found, mut notes) = (Vec::new(), Vec::new());
    read(file, text, &mut found, &mut notes);
    (found, notes)
}

fn yaml_entries(n: usize) -> String {
    let mut text = String::from("databaseChangeLog:\n");
    for i in 0..n {
        text.push_str(&format!("- createTable: {{tableName: t{i}}}\n"));
    }
    text
}

fn best_of_three(file: &str, text: &str) -> u128 {
    (0..3)
        .map(|_| {
            let start = Instant::now();
            run(file, text);
            start.elapsed().as_micros()
        })
        .min()
        .unwrap()
}

#[test]
fn a_full_megabyte_of_createtable_entries_reads_linearly() {
    let (small, large) = (yaml_entries(5_000), yaml_entries(20_000));
    assert_eq!(run("a.yaml", &large).0.len(), 20_000);
    let ratio =
        best_of_three("a.yaml", &large) as f64 / best_of_three("a.yaml", &small).max(1) as f64;
    eprintln!("growth ratio (4x input): {ratio:.2}");
    assert!(ratio < 8.0, "ratio {ratio}");
}

#[test]
fn an_alias_bomb_neither_stalls_nor_blows_up() {
    let mut text = String::from("databaseChangeLog:\n  - &a0 [x, x, x, x, x, x, x, x, x]\n");
    for i in 1..10 {
        let refs = vec![format!("*a{}", i - 1); 9].join(", ");
        text.push_str(&format!("  - &a{i} [{refs}]\n"));
    }
    let start = Instant::now();
    let (found, notes) = run("bomb.yaml", &text);
    assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
    assert!(found.is_empty());
    assert_eq!(
        notes.len(),
        1,
        "alias expansion is refused by serde_yaml_ng: repetition limit"
    );
}

#[test]
fn deeply_nested_json_and_yaml_are_one_diagnostic() {
    let json = format!(
        "{{\"databaseChangeLog\": {}{}",
        "[".repeat(100_000),
        "]".repeat(100_000)
    );
    let (found, notes) = run("deep.json", &json);
    assert!(found.is_empty());
    assert_eq!(notes.len(), 1, "{}", notes.len());
    let yaml = format!(
        "databaseChangeLog: {}{}",
        "[".repeat(100_000),
        "]".repeat(100_000)
    );
    assert_eq!(run("deep.yaml", &yaml).1.len(), 1);
}

#[test]
fn a_one_megabyte_single_line_and_non_changelogs_do_not_panic() {
    let line = format!("{{\"databaseChangeLog\": [\"{}\"]}}", "x".repeat(1 << 20));
    assert!(run("a.json", &line).1.is_empty());
    for (file, text) in [
        ("a.yaml", ""),
        ("a.json", "{"),
        ("a.xml", "<"),
        ("a.xml", "<?xml"),
    ] {
        assert!(run(file, text).1.is_empty(), "{file}");
    }
}

#[test]
fn a_tables_name_in_a_string_or_comment_does_not_shift_the_lines() {
    let text = "databaseChangeLog:\n  - changeSet:\n      changes:\n        # tableName: nope\n        - createTable:\n            tableName: a\n";
    let (found, _) = run("a.yaml", text);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].line, 6);
}
