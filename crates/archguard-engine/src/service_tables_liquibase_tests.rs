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

/// Name, text of N repetitions, N.
type Shape = (&'static str, fn(usize) -> String, usize);

const HEADER: &str = "databaseChangeLog: ";

/// Best of three of the 4N run over the best of three of the N run (the small one at least 1 ms).
fn growth(make: impl Fn(usize) -> String, n: usize) -> f64 {
    let (small, large) = (make(n), make(4 * n));
    best_of_three("g.yaml", &large) as f64 / best_of_three("g.yaml", &small).max(1_000) as f64
}

/// Brackets in quoted scalars and comments must neither raise nor lower the nesting count:
/// each of these is real flow nesting that libyaml parses in quadratic time.
#[test]
fn flow_nesting_hidden_behind_quoted_brackets_and_comments_is_refused_in_linear_time() {
    let shapes: [Shape; 3] = [
        (
            "quoted ] and comma",
            |n| format!("{HEADER}{}", "[\"]\",".repeat(n)),
            3000,
        ),
        (
            "quoted ] and space",
            |n| format!("{HEADER}{}", "[\"]\", ".repeat(n)),
            3000,
        ),
        (
            "comment ]",
            |n| format!("{HEADER}{}", "[ # ]\n".repeat(n)),
            6000,
        ),
    ];
    let mut bad = Vec::new();
    for (name, make, n) in shapes {
        let ratio = growth(make, n);
        eprintln!("{name}: ratio {ratio:.1}");
        let notes = run("g.yaml", &make(4 * n)).1;
        bad.extend((ratio >= 8.0 || notes.len() != 1).then(|| format!("{name}: ratio {ratio}")));
    }
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn other_deep_flow_shapes_are_refused_quickly() {
    for text in [
        format!("{HEADER}{}", "{a: ".repeat(100_000)),
        format!("{HEADER}{}", "[{".repeat(100_000)),
        format!("{HEADER}{}", "[&a ']',".repeat(30_000)),
    ] {
        let start = Instant::now();
        let notes = run("g.yaml", &text).1;
        assert!(start.elapsed().as_millis() < 500, "{:?}", start.elapsed());
        assert_eq!(notes.len(), 1);
    }
}

#[test]
fn brackets_in_quotes_and_comments_and_moderate_nesting_are_read_normally() {
    let text = "databaseChangeLog:\n  - changeSet:\n      id: 1\n      author: 'it''s [a]'\n      comment: \"see [docs] and ]]\" # TODO ] }\n      changes:\n        - createTable: {tableName: a, remarks: \"x [y\", columns: [{column: {name: id, constraints: [{nullable: false}]}}]}\n        # TODO ] ]\n        - createTable:\n            tableName: b # [\n";
    let (found, notes) = run("g.yaml", text);
    let names: Vec<_> = found.iter().filter_map(|m| m.name.clone()).collect();
    assert_eq!(names, ["a", "b"]);
    assert!(
        notes.is_empty(),
        "{:?}",
        notes.iter().map(|n| &n.1.message).collect::<Vec<_>>()
    );
}

fn names(file: &str, text: &str) -> (Vec<String>, usize) {
    let (found, notes) = run(file, text);
    (
        found.into_iter().filter_map(|m| m.name).collect(),
        notes.len(),
    )
}

#[test]
fn nothing_inside_a_rollback_is_read() {
    let yaml = "databaseChangeLog:\n  - changeSet:\n      changes:\n        - createTable:\n            tableName: a\n      rollback:\n        - dropTable:\n            tableName: a\n        - createTable:\n            tableName: b\n";
    assert_eq!(names("a.yaml", yaml), (vec!["a".to_owned()], 0));
    let only = "databaseChangeLog:\n  - changeSet:\n      changes:\n        - sql: x\n      rollback:\n        - createTable:\n            tableName: b\n";
    assert_eq!(names("a.yaml", only), (vec![], 0));
    let text = "databaseChangeLog:\n  - changeSet:\n      changes:\n        - createTable:\n            tableName: a\n      rollback: drop table a\n  - changeSet:\n      changes:\n        - createTable:\n            tableName: c\n";
    assert_eq!(
        names("a.yaml", text),
        (vec!["a".to_owned(), "c".to_owned()], 0)
    );
    let json = r#"{"databaseChangeLog": [{"changeSet": {"changes": [{"createTable": {"tableName": "a"}}], "rollback": [{"dropTable": {"tableName": "a"}}, {"createTable": {"tableName": "b"}}]}}]}"#;
    assert_eq!(names("a.json", json), (vec!["a".to_owned()], 0));
}

#[test]
fn nothing_inside_an_xml_rollback_is_read_whatever_its_prefix() {
    let xml = r#"<databaseChangeLog><changeSet id="1"><createTable tableName="a"/><rollback><dropTable tableName="a"/><createTable tableName="b"/></rollback></changeSet></databaseChangeLog>"#;
    assert_eq!(names("a.xml", xml), (vec!["a".to_owned()], 0));
    let prefixed = r#"<l:databaseChangeLog xmlns:l="x"><l:changeSet id="1"><l:rollback><l:createTable tableName="b"/></l:rollback></l:changeSet></l:databaseChangeLog>"#;
    assert_eq!(names("a.xml", prefixed), (vec![], 0));
    let empty = r#"<databaseChangeLog><changeSet id="1"><createTable tableName="a"/><rollback/></changeSet><changeSet id="2"><createTable tableName="c"/></changeSet></databaseChangeLog>"#;
    assert_eq!(
        names("a.xml", empty),
        (vec!["a".to_owned(), "c".to_owned()], 0)
    );
}

#[test]
fn an_xml_element_with_very_many_attributes_is_refused_in_linear_time() {
    let make = |n: usize| {
        let attrs: String = (0..n).map(|i| format!("a{i:05}=\"1\" ")).collect();
        format!("<databaseChangeLog><x {attrs}/></databaseChangeLog>")
    };
    let ratio = best_of_three("g.xml", &make(60_000)) as f64
        / best_of_three("g.xml", &make(15_000)).max(1_000) as f64;
    eprintln!("xml attributes ratio: {ratio:.1}");
    assert!(ratio < 8.0, "ratio {ratio}");
    assert_eq!(run("g.xml", &make(60_000)).1.len(), 1);
}

#[test]
fn many_quotes_and_equals_signs_in_text_and_cdata_are_no_attributes() {
    let sql = "x = 'a' ".repeat(5_000);
    let text = format!(
        "<databaseChangeLog><changeSet id=\"1\"><sql><![CDATA[ a<b {sql} ]]></sql><!-- <c {sql} --><createTable tableName=\"t\"/></changeSet></databaseChangeLog>"
    );
    assert_eq!(names("g.xml", &text), (vec!["t".to_owned()], 0));
}
