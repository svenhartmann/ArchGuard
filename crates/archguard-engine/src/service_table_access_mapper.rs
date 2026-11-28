//! SQL statements of MyBatis mapper XML files (ADR 0012): the text of `<select>`,
//! `<insert>`, `<update>` and `<delete>` in a file whose root element is `mapper` is SQL by
//! definition. Dynamic tags and `${…}` are not evaluated: the statement is built at run time.
use super::access::{Accesses, Outcome, Reader, is_procedure_call};
use super::sql_ddl::{Dialect, Note};
use crate::project_files::read_repo_file;
use roxmltree::{Document, Node, ParsingOptions};
use std::{fs::File, io::Read, path::Path};

/// The statement text with `#{…}` and JDBC's `?` as named parameters (every dialect reads
/// `:name`, the PostgreSQL one not `?`); `None` when it holds `${…}`.
pub(super) fn parameters(text: &str) -> Option<String> {
    if text.contains("${") {
        return None;
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find("#{") {
        out.push_str(&rest[..open].replace('?', ":p"));
        match rest[open..].find('}') {
            Some(close) => {
                out.push_str(":p");
                rest = &rest[open + close + 1..];
            }
            None => {
                rest = &rest[open..];
                break;
            }
        }
    }
    out.push_str(&rest.replace('?', ":p"));
    Some(out)
}

/// The accesses and diagnostics of the statements of one XML file; files that are no
/// mapper cost one look at the prolog.
pub(super) fn read(
    file: &str,
    text: &str,
    dialect: Dialect,
    found: &mut Accesses,
    notes: &mut Vec<(String, Note)>,
) {
    if !is_mapper(text) {
        return;
    }
    let mut reader = Reader::new(file, dialect, found, notes);
    // DTDs only declare entities; external ones are never fetched.
    let options = ParsingOptions {
        allow_dtd: true,
        ..ParsingOptions::default()
    };
    let doc = match Document::parse_with_options(text, options) {
        Ok(doc) => doc,
        Err(e) => return reader.apply(Outcome::NotRead, e.pos().row),
    };
    let root = doc.root_element();
    if !root.has_tag_name("mapper") {
        return;
    }
    let starts: Vec<usize> = text.match_indices('\n').map(|(i, _)| i).collect();
    for node in root.children().filter(|n| {
        n.is_element()
            && matches!(
                n.tag_name().name(),
                "select" | "insert" | "update" | "delete"
            )
    }) {
        let line = starts.partition_point(|&n| n < node.range().start) as u32 + 1;
        let outcome = statement(&reader, node);
        reader.apply(outcome, line);
    }
}

/// One statement element: its text, `Built` when it has dynamic content.
fn statement(reader: &Reader, node: Node) -> Outcome {
    if node.attribute("statementType") == Some("CALLABLE") {
        return Outcome::Nothing;
    }
    let mut sql = String::new();
    for child in node.children() {
        if child.is_text() {
            sql.push_str(child.text().unwrap_or(""));
        } else if child.is_element() && !child.has_tag_name("selectKey") {
            return Outcome::Built;
        }
    }
    let sql = sql.trim();
    if is_procedure_call(sql) {
        return Outcome::Nothing;
    }
    match parameters(sql) {
        Some(sql) => reader.outcome(&sql),
        None => Outcome::Built,
    }
}

/// A source file as `read_repo_file` reads it. An XML file over the limit that does not
/// start like a mapper (its first 8 KiB) reads as empty: it is no finding.
pub(super) fn read_source(
    root: &Path,
    rel: &str,
    ext: &str,
    limit: u64,
) -> std::io::Result<Vec<u8>> {
    let bytes = read_repo_file(root, Path::new(rel), limit);
    if bytes.is_ok() || ext != "xml" {
        return bytes;
    }
    let mut head = Vec::new();
    let open = File::open(root.join(rel)).and_then(|f| f.take(8192).read_to_end(&mut head));
    if open.is_ok() && !is_mapper(&String::from_utf8_lossy(&head)) {
        return Ok(Vec::new());
    }
    bytes
}

/// The first element after the prolog (declaration, comments, DOCTYPE) is `mapper`.
fn is_mapper(text: &str) -> bool {
    let mut rest = text.trim_start_matches('\u{feff}').trim_start();
    loop {
        let skipped = if let Some(t) = rest.strip_prefix("<?") {
            t.split_once("?>").map(|(_, r)| r)
        } else if let Some(t) = rest.strip_prefix("<!--") {
            t.split_once("-->").map(|(_, r)| r)
        } else if let Some(t) = rest.strip_prefix("<!DOCTYPE") {
            doctype_end(t).map(|n| &t[n..])
        } else {
            break;
        };
        match skipped {
            Some(r) => rest = r.trim_start(),
            None => return false,
        }
    }
    rest.strip_prefix("<mapper")
        .is_some_and(|t| t.starts_with(|c: char| c.is_whitespace() || c == '>' || c == '/'))
}

/// Index after the `>` that ends a DOCTYPE (an internal subset in `[…]` may hold `>`).
fn doctype_end(text: &str) -> Option<usize> {
    let mut subset = false;
    for (i, c) in text.char_indices() {
        match c {
            '[' => subset = true,
            ']' => subset = false,
            '>' if !subset => return Some(i + 1),
            _ => {}
        }
    }
    None
}
