//! SQL string literals as table accesses (ADR 0012, tickets 18 ff.): modes, lookalikes,
//! limits and growth, over the text of one C# file.
use super::access::Accesses;
use super::access_csharp::read;
use super::sql_ddl::Dialect;
use archguard_core::{AccessMode, ServiceDatastores, ServiceEvidence, TableAccess};
use std::time::Instant;

/// `schema.table mode @lines` of every access and the SQL diagnostics of one file.
pub(super) fn run(text: &str, dialect: Dialect) -> (Vec<String>, Vec<String>) {
    let (mut found, mut notes) = (Accesses::default(), Vec::new());
    read("R.cs", text, dialect, &mut found, &mut notes);
    let mut out: Vec<String> = found
        .iter()
        .map(|((schema, table, mode), evidence)| {
            let mode = match mode {
                AccessMode::Read => "read",
                AccessMode::Write => "write",
            };
            let lines: Vec<String> = evidence
                .iter()
                .map(|e| e.line.unwrap().to_string())
                .collect();
            let table = match schema {
                Some(s) => format!("{s}.{table}"),
                None => table.clone(),
            };
            format!("{table} {mode} @{}", lines.join(","))
        })
        .collect();
    out.sort();
    (out, notes.into_iter().map(|(_, n)| n.message).collect())
}

/// Accesses of one C# file holding `body` as the body of a class.
fn cs(body: &str) -> (Vec<String>, Vec<String>) {
    run(&format!("class R {{\n{body}\n}}\n"), Dialect::Generic)
}

#[test]
fn statements_name_their_tables_with_the_right_mode() {
    for (sql, want) in [
        (
            "SELECT * FROM orders o JOIN items i ON i.o = o.id",
            vec!["items read @2", "orders read @2"],
        ),
        (
            "INSERT INTO orders (id) VALUES (@id)",
            vec!["orders write @2"],
        ),
        (
            "INSERT INTO archive (id) SELECT id FROM orders WHERE id = @id",
            vec!["archive write @2", "orders read @2"],
        ),
        (
            "UPDATE orders SET a = 1 WHERE id IN (SELECT id FROM stale)",
            vec!["orders write @2", "stale read @2"],
        ),
        ("DELETE FROM orders WHERE id = @id", vec!["orders write @2"]),
        (
            "DELETE FROM orders USING stale WHERE orders.id = stale.id",
            vec!["orders write @2", "stale read @2"],
        ),
        (
            "MERGE INTO t USING s ON t.id = s.id WHEN MATCHED THEN UPDATE SET a = s.a",
            vec!["s read @2", "t write @2"],
        ),
        (
            "WITH c AS (SELECT * FROM a) SELECT * FROM c JOIN b ON b.x = c.x",
            vec!["a read @2", "b read @2"],
        ),
        (
            "SELECT * FROM a WHERE EXISTS (SELECT 1 FROM b WHERE b.x = a.x)",
            vec!["a read @2", "b read @2"],
        ),
        (
            "SELECT (SELECT max(x) FROM b) AS m FROM a",
            vec!["a read @2", "b read @2"],
        ),
        (
            "SELECT * FROM Shop.\"Orders\" WHERE id = @id",
            vec!["shop.orders read @2"],
        ),
    ] {
        let (got, notes) = cs(&format!("    string q = \"{}\";", sql.replace('"', "\\\"")));
        assert_eq!(got, want, "{sql}");
        assert!(notes.is_empty(), "{sql}: {notes:?}");
    }
}

#[test]
fn a_table_function_or_no_table_is_no_access() {
    let (got, notes) = cs("    string q = \"SELECT * FROM generate_series(1, 3)\";");
    assert!(got.is_empty() && notes.is_empty(), "{got:?} {notes:?}");
    let (got, notes) = cs("    string q = \"SELECT 1 + 1, (2)\";");
    assert!(got.is_empty() && notes.is_empty(), "{got:?} {notes:?}");
}

#[test]
fn prose_that_starts_like_sql_is_nothing() {
    for prose in [
        "Select a file from the list",
        "Update available",
        "Delete from cart?",
        "insert into the slot",
        "select all",
    ] {
        let (got, notes) = cs(&format!("    string t = \"{prose}\";"));
        assert!(
            got.is_empty() && notes.is_empty(),
            "{prose}: {got:?} {notes:?}"
        );
    }
}

#[test]
fn the_prose_rule_accepts_plain_upper_case_statements_and_marked_ones() {
    for sql in [
        "SELECT Id FROM Users",
        "select id from users where a = 1",
        "select u.id from users u",
        "select id, name from users",
    ] {
        let (got, _) = cs(&format!("    string q = \"{sql}\";"));
        assert_eq!(got.len(), 1, "{sql}: {got:?}");
    }
}

#[test]
fn the_same_table_twice_is_one_access_with_two_evidence_lines() {
    let (got, _) = cs(
        "    string a = \"SELECT * FROM t WHERE a = 1\";\n    string b = \"SELECT * FROM t WHERE b = 2\";",
    );
    assert_eq!(got, ["t read @2,3"]);
}

#[test]
fn a_literal_over_the_cap_or_too_deep_is_a_diagnostic_and_no_partial_list() {
    let wide = format!(
        "SELECT * FROM t WHERE {}",
        vec!["a = 1"; 5000].join(" AND ")
    );
    let deep = format!("SELECT * FROM t WHERE x = {}1", "1 + ".repeat(5000));
    let (got, notes) = cs(&format!(
        "    string a = \"{wide}\";\n    string b = \"{deep}\";"
    ));
    assert!(got.is_empty(), "{got:?}");
    assert_eq!(notes.len(), 2, "{notes:?}");
    assert!(notes.iter().all(|n| n.contains("SQL string not read")));
}

#[test]
fn huge_left_deep_literals_return_on_a_small_stack() {
    let shapes = [
        format!(
            "SELECT * FROM t WHERE {}",
            vec!["a = 1"; 50_000].join(" AND ")
        ),
        format!("SELECT * FROM t WHERE x = {}1", "1 + ".repeat(50_000)),
        format!(
            "SELECT * FROM t UNION {}",
            vec!["SELECT * FROM t"; 50_000].join(" UNION ")
        ),
        format!("SELECT {}1 FROM t", "(".repeat(50_000)),
    ];
    let text: String = shapes
        .iter()
        .map(|s| format!("class R {{ string q = \"{s}\"; }}\n"))
        .collect();
    let (got, notes) = std::thread::Builder::new()
        .stack_size(2 << 20)
        .spawn(move || run(&text, Dialect::Generic))
        .unwrap()
        .join()
        .unwrap();
    assert!(got.is_empty(), "{got:?}");
    assert_eq!(notes.len(), 4, "{notes:?}");
}

#[test]
fn many_unreadable_strings_give_a_bounded_number_of_diagnostics() {
    let body: String = (0..2000)
        .map(|i| format!("    string q{i} = \"SELECT * FROM \" + t{i};\n"))
        .collect();
    let (_, notes) = cs(&body);
    assert!(notes.len() <= 25, "{}", notes.len());
    assert!(
        notes.last().unwrap().contains("Further SQL strings"),
        "{:?}",
        notes.last()
    );
}

#[test]
fn the_dialect_of_the_service_reads_its_quoting() {
    let text =
        "class R { string q = \"SELECT * FROM [dbo].[Orders] WITH (NOLOCK) WHERE id = @id\"; }\n";
    assert_eq!(run(text, Dialect::MsSql).0, ["dbo.orders read @1"]);
    let (got, notes) = run(text, Dialect::Postgres);
    assert!(got.is_empty(), "{got:?}");
    assert_eq!(notes.len(), 1, "{notes:?}");
}

#[test]
fn without_accesses_the_json_has_no_accesses_key() {
    let json = serde_json::to_string(&ServiceDatastores::default()).unwrap();
    assert!(!json.contains("accesses"), "{json}");
    let datastores = ServiceDatastores {
        accesses: vec![TableAccess {
            service: "s".into(),
            table: "t".into(),
            schema: None,
            mode: AccessMode::Read,
            evidence: Vec::<ServiceEvidence>::new(),
        }],
        ..Default::default()
    };
    let json = serde_json::to_value(datastores).unwrap();
    assert_eq!(json["accesses"][0]["mode"], "read");
    assert!(json["accesses"][0].get("schema").is_none());
}

/// Seconds of the fastest of three runs.
fn fastest(text: &str) -> f64 {
    (0..3)
        .map(|_| {
            let t = Instant::now();
            run(text, Dialect::Generic);
            t.elapsed().as_secs_f64()
        })
        .fold(f64::MAX, f64::min)
}

#[test]
fn reading_grows_linearly_with_the_number_of_literals() {
    let file = |n: usize| -> String {
        (0..n)
            .map(|i| format!("    // note {i}\n    string q{i} = \"SELECT a, b FROM t{} WHERE id = @id\";\n    string s{i} = \"hello\";\n", i % 50))
            .collect()
    };
    let ratio = fastest(&file(24_000)) / fastest(&file(6000));
    eprintln!("growth ratio {ratio}");
    assert!(ratio < 8.0, "ratio {ratio}");
}

#[test]
fn reading_grows_linearly_with_the_length_of_a_line_and_of_the_file() {
    let file = |n: usize| -> String {
        format!(
            "class R {{ string q = \"SELECT * FROM t WHERE a = 1\"; {} }}\n",
            "int x = 1; // \"\n".repeat(n)
        )
    };
    let ratio = fastest(&file(160_000)) / fastest(&file(40_000));
    eprintln!("growth ratio {ratio}");
    assert!(ratio < 8.0, "ratio {ratio}");
}
