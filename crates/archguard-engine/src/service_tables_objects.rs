//! Views, indexes, procedures, functions and triggers a `.sql` statement creates. The head
//! (`CREATE [OR REPLACE | OR ALTER] .. kind name`) is read from tokens, so a body sqlparser
//! cannot read (T-SQL `BEGIN .. END`, PL/SQL, MySQL `DELIMITER`) keeps the object.
use archguard_core::{DbObject, DbObjectKind, ServiceEvidence};
use sqlparser::ast::{Query, SetExpr, Statement, TableFactor, TableWithJoins};
use sqlparser::dialect::Dialect;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan};
use std::collections::{BTreeMap, BTreeSet};

/// Tokens of the head that may stand between `CREATE` and the kind word; the window keeps
/// `CREATE PACKAGE BODY .. FUNCTION` (and any other lookalike) from matching.
const MODIFIERS: [&str; 15] = [
    "or",
    "replace",
    "alter",
    "materialized",
    "unique",
    "clustered",
    "nonclustered",
    "temp",
    "temporary",
    "recursive",
    "editionable",
    "noneditionable",
    "definer",
    "algorithm",
    "sql",
];
/// Words after the kind or the name that are no part of either.
const SKIP: [&str; 5] = ["if", "not", "exists", "concurrently", "only"];
/// Tokens searched for `ON <table>` after the name of an index or trigger.
const ON_WINDOW: usize = 40;

/// One object found in a file; `tables` as in `DbObject`.
pub(super) struct Found {
    pub kind: DbObjectKind,
    pub schema: Option<String>,
    pub name: String,
    pub tables: Vec<String>,
    pub line: u32,
    pub pointer: &'static str,
}

fn is(t: &Token, word: &str) -> bool {
    matches!(t, Token::Word(w) if w.quote_style.is_none() && w.value.eq_ignore_ascii_case(word))
}

fn any(t: &Token, words: &[&str]) -> bool {
    words.iter().any(|w| is(t, w))
}

/// Tokens before the statement proper: whitespace, the `/` or `//` that ends a PL/SQL or
/// MySQL body, and a `DELIMITER x` line.
pub(super) fn lead(stmt: &[TokenWithSpan]) -> usize {
    let mut i = 0;
    while let Some(t) = stmt.get(i) {
        i += 1;
        match &t.token {
            Token::Whitespace(_) | Token::Div => {}
            tok if is(tok, "delimiter") => {
                while stmt
                    .get(i)
                    .is_some_and(|n| n.span.start.line == t.span.start.line)
                {
                    i += 1;
                }
            }
            _ => return i - 1,
        }
    }
    i
}

/// The object a `CREATE` statement makes: `None` when it makes none of the five kinds,
/// `Err` (a diagnostic message) when the head names the kind but not the object.
pub(super) fn read(
    stmt: &[TokenWithSpan],
    line: u32,
    parsing: &dyn Dialect,
) -> Option<Result<Found, String>> {
    let toks: Vec<&Token> = stmt
        .iter()
        .map(|t| &t.token)
        .filter(|t| !matches!(t, Token::Whitespace(_)))
        .collect();
    let (kind, pointer, at) = kind(&toks)?;
    let name = (|| {
        let mut i = at + 1;
        while toks.get(i).is_some_and(|t| any(t, &SKIP)) {
            i += 1;
        }
        // An unnamed index (`CREATE INDEX ON t`) has no name to list.
        let (parts, _) = name(&toks, i).filter(|_| !toks.get(i).is_some_and(|t| is(t, "on")))?;
        Some(parts)
    })();
    let Some(mut parts) = name else {
        return Some(Err(format!(
            "line {line}: {pointer} without a readable name; the object is not listed."
        )));
    };
    let name = parts.pop()?;
    let tables = match kind {
        DbObjectKind::View => view_sources(stmt, parsing),
        DbObjectKind::Index | DbObjectKind::Trigger => on_table(&toks).into_iter().collect(),
        _ => Vec::new(),
    };
    Some(Ok(Found {
        kind,
        schema: parts.pop(),
        name,
        tables,
        line,
        pointer,
    }))
}

/// The kind word of the head and its index; `None` for a statement that is no object.
fn kind(toks: &[&Token]) -> Option<(DbObjectKind, &'static str, usize)> {
    if !toks.first().is_some_and(|t| is(t, "create")) {
        return None;
    }
    for (i, t) in toks.iter().enumerate().skip(1).take(14) {
        let found = [
            ("view", DbObjectKind::View, "CREATE VIEW"),
            ("index", DbObjectKind::Index, "CREATE INDEX"),
            ("procedure", DbObjectKind::Procedure, "CREATE PROCEDURE"),
            ("proc", DbObjectKind::Procedure, "CREATE PROCEDURE"),
            ("function", DbObjectKind::Function, "CREATE FUNCTION"),
            ("trigger", DbObjectKind::Trigger, "CREATE TRIGGER"),
        ]
        .into_iter()
        .find(|(w, ..)| is(t, w));
        if let Some((_, kind, pointer)) = found {
            return Some((kind, pointer, i));
        }
        // `DEFINER = user@host`, `ALGORITHM = MERGE`: words after `=` or `@` belong to it.
        let after = matches!(toks[i - 1], Token::Eq | Token::AtSign);
        if !(any(t, &MODIFIERS) || after || matches!(t, Token::Eq | Token::AtSign)) {
            return None;
        }
    }
    None
}

/// Lowercase name parts (`schema.name`) from `i`, and the index after them.
fn name(toks: &[&Token], mut i: usize) -> Option<(Vec<String>, usize)> {
    let mut parts = Vec::new();
    loop {
        match toks.get(i) {
            Some(Token::Word(w)) => parts.push(w.value.to_lowercase()),
            _ => return None,
        }
        i += 1;
        if !matches!(toks.get(i), Some(Token::Period)) {
            return Some((parts, i));
        }
        i += 1;
    }
}

/// The table after the first `ON` of an index or trigger head.
fn on_table(toks: &[&Token]) -> Option<String> {
    let on = toks.iter().take(ON_WINDOW).position(|t| is(t, "on"))?;
    let mut i = on + 1;
    while toks.get(i).is_some_and(|t| any(t, &SKIP)) {
        i += 1;
    }
    // `ON DATABASE` / `ON ALL SERVER` triggers belong to no table.
    if toks.get(i).is_some_and(|t| any(t, &["database", "all"])) {
        return None;
    }
    name(toks, i)?.0.pop()
}

/// Source tables of a view whose statement sqlparser reads; empty otherwise.
fn view_sources(stmt: &[TokenWithSpan], parsing: &dyn Dialect) -> Vec<String> {
    let parsed = Parser::new(parsing)
        .with_tokens_with_locations(stmt.to_vec())
        .parse_statements();
    let Ok(parsed) = parsed else {
        return Vec::new();
    };
    let [Statement::CreateView(v)] = &parsed[..] else {
        return Vec::new();
    };
    let mut walk = Walk::default();
    walk.query(&v.query);
    // shortcut: tables in expression subqueries (`WHERE x IN (SELECT ..)`) are not listed.
    walk.tables.difference(&walk.ctes).cloned().collect()
}

#[derive(Default)]
struct Walk {
    ctes: BTreeSet<String>,
    tables: BTreeSet<String>,
}

impl Walk {
    fn query(&mut self, q: &Query) {
        for c in q.with.iter().flat_map(|w| &w.cte_tables) {
            self.ctes.insert(c.alias.name.value.to_lowercase());
            self.query(&c.query);
        }
        self.set_expr(&q.body);
    }

    fn set_expr(&mut self, s: &SetExpr) {
        match s {
            SetExpr::Select(sel) => sel.from.iter().for_each(|t| self.joined(t)),
            SetExpr::Query(q) => self.query(q),
            SetExpr::SetOperation { left, right, .. } => {
                self.set_expr(left);
                self.set_expr(right);
            }
            _ => {}
        }
    }

    fn joined(&mut self, t: &TableWithJoins) {
        self.factor(&t.relation);
        t.joins.iter().for_each(|j| self.factor(&j.relation));
    }

    fn factor(&mut self, f: &TableFactor) {
        match f {
            TableFactor::Table { name, .. } => {
                if let Some(i) = name.0.last().and_then(|p| p.as_ident()) {
                    self.tables.insert(i.value.to_lowercase());
                }
            }
            TableFactor::Derived { subquery, .. } => self.query(subquery),
            TableFactor::NestedJoin {
                table_with_joins, ..
            } => self.joined(table_with_joins),
            _ => {}
        }
    }
}

/// One `DbObject` per kind, schema and name of a service; its statements are the evidence.
pub(super) fn merge(service: &str, found: Vec<(String, Found)>) -> Vec<DbObject> {
    let mut all: BTreeMap<(DbObjectKind, Option<String>, String), DbObject> = BTreeMap::new();
    for (file, f) in found {
        let o = all
            .entry((f.kind, f.schema.clone(), f.name.clone()))
            .or_insert_with(|| DbObject {
                service: service.to_owned(),
                kind: f.kind,
                schema: f.schema,
                name: f.name,
                tables: Vec::new(),
                evidence: Vec::new(),
            });
        for t in f.tables {
            if !o.tables.contains(&t) {
                o.tables.push(t);
            }
        }
        o.evidence.push(ServiceEvidence {
            file,
            pointer: f.pointer.into(),
            line: Some(f.line),
            description: "SQL statement creates the object.".into(),
        });
    }
    all.into_values()
        .map(|mut o| {
            o.tables.sort();
            o
        })
        .collect()
}
