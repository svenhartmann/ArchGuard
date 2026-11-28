//! C# string forms as SQL literals (ticket 18): regular, verbatim, raw, interpolated,
//! concatenated; comments and char literals; evidence lines; the files of `unread/`.
use super::service_table_access_tests::run;
use super::sql_ddl::Dialect;
use std::{fs, path::Path};

fn one(file: &str) -> (Vec<String>, Vec<String>) {
    run(file, Dialect::Generic)
}

#[test]
fn regular_verbatim_and_raw_literals_are_read() {
    let src = "class R {\n    string a = \"SELECT * FROM a WHERE x = \\\"1\\\"\";\n    string b = @\"SELECT *\n        FROM dbo.b WHERE n = \"\"x\"\"\";\n    string c = \"\"\"\n        SELECT * FROM c WHERE n = \"x\"\n        \"\"\";\n}\n";
    let (got, notes) = one(src);
    assert_eq!(got, ["a read @2", "c read @5", "dbo.b read @3"]);
    assert!(notes.is_empty(), "{notes:?}");
}

#[test]
fn raw_literals_with_more_quotes_and_without_holes_are_read() {
    let src = "class R {\n    string a = $\"SELECT * FROM a WHERE x = 1\";\n    string b = $@\"SELECT * FROM b WHERE y = 1\";\n    string c = \"\"\"\"\n        SELECT * FROM c WHERE n = '\"\"\"'\n        \"\"\"\";\n}\n";
    let (got, notes) = one(src);
    assert_eq!(got, ["a read @2", "b read @3", "c read @4"]);
    assert!(notes.is_empty(), "{notes:?}");
}

#[test]
fn escaped_braces_are_no_hole() {
    let (got, notes) = one("class R { string a = $\"SELECT * FROM a WHERE j = '{{}}'\"; }\n");
    assert_eq!(got, ["a read @1"]);
    assert!(notes.is_empty(), "{notes:?}");
}

#[test]
fn run_time_built_strings_are_diagnosed_and_name_no_table() {
    let src = "class R {\n    string a = $\"SELECT * FROM {t} WHERE x = 1\";\n    string b = $$\"\"\"SELECT * FROM {{t}} WHERE x = 1\"\"\";\n    string c = \"SELECT * FROM \" + t;\n    string d = \"UPDATE t SET a = 1 WHERE \" +\n        cond;\n}\n";
    let (got, notes) = one(src);
    assert!(got.is_empty(), "{got:?}");
    assert_eq!(notes.len(), 4, "{notes:?}");
    assert!(
        notes
            .iter()
            .all(|n| n.contains("SQL string is built at run time")),
        "{notes:?}"
    );
    assert!(notes[2].starts_with("line 4:"), "{notes:?}");
}

#[test]
fn a_wrapped_declaration_has_the_line_of_the_literal() {
    let (got, _) = one(
        "class R {\n    string q =\n        @\"SELECT *\n           FROM t WHERE a = 1\";\n}\n",
    );
    assert_eq!(got, ["t read @3"]);
}

#[test]
fn comments_and_char_literals_hide_and_keep_nothing() {
    let src = "class R {\n    // string a = \"SELECT * FROM a WHERE x = 1\";\n    /* string b = \"SELECT * FROM b WHERE x = 1\"; */\n    char q = '\"'; string c = \"SELECT * FROM c WHERE x = 1\"; // \"SELECT * FROM d WHERE x = 1\"\n}\n";
    let (got, notes) = one(src);
    assert_eq!(got, ["c read @4"]);
    assert!(notes.is_empty(), "{notes:?}");
}

#[test]
fn every_unread_fixture_is_a_diagnostic_and_no_access() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/sql-datastores/18/unread");
    let mut seen = 0;
    for entry in fs::read_dir(dir).unwrap() {
        let p = entry.unwrap().path();
        let text = fs::read_to_string(&p).unwrap();
        let (got, notes) = one(&text);
        assert!(got.is_empty(), "{p:?}: {got:?}");
        assert_eq!(notes.len(), 1, "{p:?}: {notes:?}");
        seen += 1;
    }
    assert_eq!(seen, 6);
}

#[test]
fn unparsable_statement_text_says_not_read() {
    let (_, notes) = one("class R { string q = \"SELECT id, FROM WHERE (\"; }\n");
    assert!(notes[0].contains("SQL string not read"), "{notes:?}");
}
