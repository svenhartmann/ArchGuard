//! SQL string literals as table accesses (ADR 0012): what a literal must look like to
//! count as SQL, which tables it reads or writes, and the diagnostics for the rest.
//! A language reader finds the literals and calls [`Reader::literal`] or [`Reader::built`].
use super::objects::relations;
use super::sql_ddl::{Dialect, Note};
use archguard_core::{AccessMode, ServiceEvidence, TableAccess};
use sqlparser::ast::{FromTable, ObjectName, Statement, TableFactor, TableObject};
use sqlparser::parser::Parser;
use std::collections::BTreeMap;

/// A literal over this many bytes is not parsed: its token count (and so the depth of its
/// syntax tree) stays below what the visit and dropping the tree survive on a 2 MB stack.
pub(super) const MAX_LITERAL_BYTES: usize = 16 * 1024;
/// Diagnostics one file may add; the next one says that more were left out.
const MAX_NOTES: usize = 20;
const BUILT: &str = "SQL string is built at run time; the tables it names are unknown.";
const NOT_READ: &str = "SQL string not read: it does not parse as one statement, or it is too large or nested; the tables it names are unknown.";
const MORE: &str =
    "Further SQL strings in this file were not read or are built at run time; they are not listed.";

/// (schema, table, mode) → the literals that read or write it, in file order.
pub(super) type Accesses = BTreeMap<(Option<String>, String, AccessMode), Vec<ServiceEvidence>>;

/// Reads the literals of one file into a service's accesses and diagnostics.
pub(super) struct Reader<'a> {
    pub file: &'a str,
    pub dialect: Dialect,
    pub found: &'a mut Accesses,
    pub notes: &'a mut Vec<(String, Note)>,
    pub budget: usize,
}

impl<'a> Reader<'a> {
    pub fn new(
        file: &'a str,
        dialect: Dialect,
        found: &'a mut Accesses,
        notes: &'a mut Vec<(String, Note)>,
    ) -> Self {
        Reader {
            file,
            dialect,
            found,
            notes,
            budget: MAX_NOTES,
        }
    }

    fn note(&mut self, line: u32, message: &str) {
        let message = match self.budget {
            0 => return,
            1 => MORE.to_owned(),
            _ => format!("line {line}: {message}"),
        };
        self.budget -= 1;
        let note = Note {
            message,
            gap: false,
        };
        self.notes.push((self.file.to_owned(), note));
    }

    /// A string assembled at run time (hole, `+`, format, builder): a diagnostic when the
    /// part at the literal looks like SQL.
    pub fn built(&mut self, text: &str, line: u32) {
        if starts_like_dml(text) && looks_like_sql(text) {
            self.note(line, BUILT);
        }
    }

    /// A complete string literal; `assembled` when a format or builder call takes it, so a
    /// fragment that does not parse is a run-time string and no unreadable one.
    pub fn literal(&mut self, text: &str, line: u32, assembled: bool) {
        if !starts_like_dml(text) {
            return;
        }
        if text.len() > MAX_LITERAL_BYTES {
            return self.note(line, NOT_READ);
        }
        if !looks_like_sql(text) {
            return;
        }
        let parsing = self.dialect.parsing();
        let parsed = Parser::new(&*parsing)
            .try_with_sql(text)
            .and_then(|mut p| p.parse_statements());
        let Ok(statements) = parsed else {
            return self.note(line, if assembled { BUILT } else { NOT_READ });
        };
        let mut tables = Vec::new();
        for statement in &statements {
            match touched(statement) {
                Some(found) => tables.extend(found),
                None => return self.note(line, NOT_READ),
            }
        }
        for (schema, table, mode) in tables {
            let evidence = ServiceEvidence {
                file: self.file.to_owned(),
                pointer: "SqlLiteral".into(),
                line: Some(line),
                description: "SQL string literal names the table.".into(),
            };
            let list = self.found.entry((schema, table, mode)).or_default();
            if list.last() != Some(&evidence) {
                list.push(evidence);
            }
        }
    }
}

/// The first three words of `text` after whitespace and SQL comments.
fn words(text: &str) -> [&str; 3] {
    let mut rest = text;
    loop {
        rest = rest.trim_start();
        if let Some(r) = rest.strip_prefix("--") {
            rest = r.split_once('\n').map_or("", |(_, r)| r);
        } else if let Some(r) = rest.strip_prefix("/*") {
            rest = r.split_once("*/").map_or("", |(_, r)| r);
        } else {
            break;
        }
    }
    let mut it = rest
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|w| !w.is_empty());
    [(); 3].map(|()| it.next().unwrap_or(""))
}

/// `select`, `update`, `insert into`, `delete from` or `merge into` first; the lookalike
/// "Update available" has no `set`, but is excluded by [`looks_like_sql`] and the parse.
pub(super) fn starts_like_dml(text: &str) -> bool {
    let [first, second, third] = words(text);
    let second = second.to_ascii_lowercase();
    match first.to_ascii_lowercase().as_str() {
        "select" | "update" => true,
        // `WITH name AS (` or `WITH RECURSIVE`: a CTE, not "With love".
        "with" => second == "recursive" || third.eq_ignore_ascii_case("as"),
        "insert" | "merge" => second == "into",
        "delete" => second == "from",
        _ => false,
    }
}

/// The rule that tells a statement from a sentence that starts with a SQL word (spec E13):
/// the first word is written in capitals (`SELECT`), or the text has SQL punctuation
/// (`* = , (` `[` a backtick, `@p` `:p` `$1` parameters, a qualified `a.b`), or a clause
/// word other than `from`/`into` (`where`, `join`, `set`, `values`, `group`, `order`, ...).
pub(super) fn looks_like_sql(text: &str) -> bool {
    const CLAUSES: [&str; 9] = [
        "where", "join", "set", "values", "group", "order", "having", "union", "limit",
    ];
    let [first, ..] = words(text);
    if first.chars().all(|c| c.is_ascii_uppercase()) {
        return true;
    }
    let b = text.as_bytes();
    let punctuation = b.iter().enumerate().any(|(i, &c)| match c {
        b'*' | b'=' | b',' | b'(' | b'[' | b'`' => true,
        b'@' | b':' | b'$' => b.get(i + 1).is_some_and(|n| n.is_ascii_alphanumeric()),
        b'.' => {
            i > 0
                && b[i - 1].is_ascii_alphanumeric()
                && b.get(i + 1).is_some_and(|n| n.is_ascii_alphabetic())
        }
        _ => false,
    });
    punctuation
        || text
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .any(|w| CLAUSES.iter().any(|k| w.eq_ignore_ascii_case(k)))
}

fn key(name: &ObjectName) -> Option<(Option<String>, String)> {
    let parts: Vec<String> = name
        .0
        .iter()
        .map(|p| p.as_ident().map(|i| i.value.to_lowercase()))
        .collect::<Option<_>>()?;
    let (table, rest) = parts.split_last()?;
    Some((rest.last().cloned(), table.clone()))
}

fn factor(f: &TableFactor) -> Option<(Option<String>, String)> {
    match f {
        TableFactor::Table { name, .. } => key(name),
        _ => None,
    }
}

/// (schema, table, mode) of one statement; empty for a statement that is no
/// SELECT/INSERT/UPDATE/DELETE/MERGE or names no table; `None` when the visit gave up. A
/// table both written and read by the statement counts as written only.
fn touched(s: &Statement) -> Option<Vec<(Option<String>, String, AccessMode)>> {
    let mut writes = Vec::new();
    match s {
        Statement::Query(_) => {}
        Statement::Insert(i) => {
            if let TableObject::TableName(n) = &i.table {
                writes.extend(key(n));
            }
        }
        Statement::Update(u) => writes.extend(factor(&u.table.relation)),
        Statement::Delete(d) => {
            let (FromTable::WithFromKeyword(from) | FromTable::WithoutKeyword(from)) = &d.from;
            writes.extend(from.iter().filter_map(|t| factor(&t.relation)));
        }
        Statement::Merge(m) => writes.extend(factor(&m.table)),
        _ => return Some(Vec::new()),
    }
    let reads = relations(s)?;
    let mut out: Vec<_> = writes
        .iter()
        .map(|(s, t)| (s.clone(), t.clone(), AccessMode::Write))
        .collect();
    out.extend(
        reads
            .into_iter()
            .filter(|r| !writes.contains(r))
            .map(|(s, t)| (s, t, AccessMode::Read)),
    );
    Some(out)
}

/// One `TableAccess` per schema, table and mode of a service.
pub(super) fn merge(service: &str, found: Accesses) -> Vec<TableAccess> {
    found
        .into_iter()
        .map(|((schema, table, mode), evidence)| TableAccess {
            service: service.to_owned(),
            table,
            schema,
            mode,
            evidence,
        })
        .collect()
}
