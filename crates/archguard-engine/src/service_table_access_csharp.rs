//! SQL string literals in C# (ADR 0012): regular, verbatim (`@"…"`), raw (`"""…"""`) and
//! interpolated (`$"…"`) strings, read in one pass with the comment and string state of
//! the shared C# lexer. A literal is read when it sits in an SQL position
//! ([`super::access_api`]); other literals only become candidates for known tables.
use super::access::{
    Accesses, MAX_LITERAL_BYTES, Outcome, Reader, is_procedure_call, starts_like_dml,
};
use super::access_api::{Frame, Lead, assigns_command_text, call_frame, lead, used_name};
use super::sql_ddl::{Dialect, Note};
use archguard_flow_common::lang_csharp::{Token, token_at};
use std::collections::HashSet;

/// Prefix and delimiters of a string literal.
#[derive(Clone, Copy)]
struct Form {
    dollars: usize,
    raw: bool,
    verbatim: bool,
    /// Followed by `+`: a piece of a run-time string.
    concat: bool,
    /// Interpolation holes.
    hole: bool,
}

impl Form {
    fn built(self) -> bool {
        self.concat || self.hole
    }
}

/// A literal assigned to a name: an SQL position once the name is used in one.
struct Pending {
    name: String,
    line: u32,
    outcome: Outcome,
}

/// State of one pass over a file.
struct Pass<'a> {
    reader: Reader<'a>,
    /// What each open bracket belongs to.
    stack: Vec<Frame>,
    pending: Vec<Pending>,
    used: HashSet<String>,
}

/// The accesses and diagnostics of the string literals of one C# file.
pub(super) fn read(
    file: &str,
    text: &str,
    dialect: Dialect,
    found: &mut Accesses,
    notes: &mut Vec<(String, Note)>,
) {
    let b = text.as_bytes();
    let mut pass = Pass {
        reader: Reader::new(file, dialect, found, notes),
        stack: Vec::new(),
        pending: Vec::new(),
        used: HashSet::new(),
    };
    let (mut i, mut line, mut counted) = (0, 1u32, 0);
    // Only whitespace since the last line break: `#` starts a preprocessor line.
    let mut blank = true;
    while i < b.len() {
        let c = b[i];
        let token = match c {
            b'/' | b'\'' | b'"' => token_at(b, i),
            b'#' if blank => token_at(b, i),
            _ => None,
        };
        let Some((kind, from, to, next)) = token else {
            pass.punctuation(b, i);
            blank = c == b'\n' || (blank && c.is_ascii_whitespace());
            i += 1;
            continue;
        };
        blank = false;
        if kind == Token::Literal && c == b'"' {
            line += b[counted..i].iter().filter(|&&c| c == b'\n').count() as u32;
            counted = i;
            if let Some(content) = text.get(from..to.min(b.len())) {
                pass.literal(b, i, content, line);
            }
        }
        i = next.max(i + 1);
    }
    pass.finish();
}

impl Pass<'_> {
    /// Brackets keep the call stack; `(` of an SQL call and `CommandText =` name the
    /// constant that is passed on.
    fn punctuation(&mut self, b: &[u8], i: usize) {
        match b[i] {
            b'(' => {
                let frame = call_frame(b, i);
                if frame != Frame::Other
                    && let Some(name) = used_name(b, i + 1)
                {
                    self.used.insert(name.to_owned());
                }
                self.stack.push(frame);
            }
            b'{' | b'[' => self.stack.push(Frame::Other),
            b')' | b'}' | b']' => {
                self.stack.pop();
            }
            b'=' if assigns_command_text(b, i) => {
                if let Some(name) = used_name(b, i + 1) {
                    self.used.insert(name.to_owned());
                }
            }
            _ => {}
        }
    }

    fn literal(&mut self, b: &[u8], at: usize, content: &str, line: u32) {
        let quotes = b[at..].iter().take_while(|&&c| c == b'"').count();
        let prefix = b[..at]
            .iter()
            .rev()
            .take_while(|&&c| matches!(c, b'@' | b'$'))
            .count();
        let start = at - prefix;
        let dollars = b[start..at].iter().filter(|&&c| c == b'$').count();
        let raw = quotes >= 3;
        let verbatim = !raw && b[start..at].contains(&b'@');
        let close = if raw { quotes } else { 1 };
        let end = (at + close + content.len() + close).min(b.len());
        let form = Form {
            dollars,
            raw,
            verbatim,
            concat: b[end..].trim_ascii_start().starts_with(b"+"),
            hole: dollars > 0 && has_hole(content, dollars, raw),
        };
        let top = self.stack.last().copied();
        self.place(lead(b, start, top), content, form, line);
    }

    /// Where the literal sits decides what happens to it.
    fn place(&mut self, lead: Lead, content: &str, form: Form, line: u32) {
        match lead {
            Lead::Direct(frame) => {
                let outcome = if form.concat || (form.hole && frame != Frame::Param) {
                    Outcome::Built
                } else if frame == Frame::Param && form.dollars > 0 {
                    self.parse(
                        &holes_to_params(content, form.dollars, form.raw),
                        form,
                        false,
                    )
                } else {
                    self.parse(content, form, false)
                };
                self.reader.apply(outcome, line);
            }
            Lead::Named(name) if starts_like_dml(content) => {
                if self.reader.room(line) {
                    let outcome = self.parse(content, form, form.built());
                    self.pending.push(Pending {
                        name,
                        line,
                        outcome,
                    });
                }
            }
            Lead::Other if starts_like_dml(content) && !form.built() && self.reader.room(line) => {
                let outcome = self.parse(content, form, false);
                self.reader.candidate(outcome, line);
            }
            _ => {}
        }
    }

    /// Decodes the literal and parses it; run-time built text is `Built`.
    fn parse(&self, content: &str, form: Form, built: bool) -> Outcome {
        if built {
            return Outcome::Built;
        }
        if content.len() > MAX_LITERAL_BYTES {
            return Outcome::NotRead;
        }
        let text = decode(content, form);
        if is_procedure_call(&text) {
            return Outcome::Nothing;
        }
        self.reader.outcome(&numbered_to_params(&text))
    }

    /// Named literals are SQL when their name was used in an SQL position, candidates else.
    fn finish(mut self) {
        for p in std::mem::take(&mut self.pending) {
            if self.used.contains(&p.name) {
                self.reader.apply(p.outcome, p.line);
            } else {
                self.reader.candidate(p.outcome, p.line);
            }
        }
    }
}

/// A `{` that opens an interpolation hole (a doubled `{{` is a brace; in a raw string a run
/// of as many braces as `$` signs is a hole).
fn has_hole(content: &str, dollars: usize, raw: bool) -> bool {
    let b = content.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'{' {
            let run = b[i..].iter().take_while(|&&c| c == b'{').count();
            if raw && run >= dollars || !raw && run % 2 == 1 {
                return true;
            }
            i += run;
        } else {
            i += 1;
        }
    }
    false
}

/// `content` with each interpolation hole replaced by a parameter marker: the holes of
/// `FromSql($"…")` are parameters by design.
fn holes_to_params(content: &str, dollars: usize, raw: bool) -> String {
    let mut out = String::with_capacity(content.len());
    let mut rest = content;
    while let Some(open) = rest.find('{') {
        let run = rest[open..].bytes().take_while(|&c| c == b'{').count();
        out.push_str(&rest[..open]);
        if !raw && run % 2 == 0 || raw && run < dollars {
            out.push_str(&rest[open..open + run]);
            rest = &rest[open + run..];
            continue;
        }
        let mut depth = 0usize;
        let close = rest[open..]
            .bytes()
            .position(|c| {
                depth += usize::from(c == b'{');
                depth -= usize::from(c == b'}' && depth > 0);
                depth == 0
            })
            .map_or(rest.len(), |p| open + p + 1);
        out.push_str("@p");
        rest = &rest[close..];
    }
    out.push_str(rest);
    out
}

/// `{0}`, `{1:N}`: the numbered placeholders of `ExecuteSqlRaw`, as parameter markers.
fn numbered_to_params(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let tail = &rest[open + 1..];
        let digits = tail.bytes().take_while(u8::is_ascii_digit).count();
        match tail[digits..].find('}') {
            Some(close)
                if digits > 0
                    && tail[digits..digits + close]
                        .chars()
                        .all(|c| c == ':' || c.is_alphanumeric()) =>
            {
                out.push_str("@p");
                rest = &tail[digits + close + 1..];
            }
            _ => {
                out.push('{');
                rest = tail;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The text the literal denotes: escapes and doubled quotes and braces resolved.
fn decode(content: &str, form: Form) -> String {
    let (interpolated, raw, verbatim) = (form.dollars > 0, form.raw, form.verbatim);
    if raw {
        return content.to_owned();
    }
    let mut out = String::with_capacity(content.len());
    let mut chars = content.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if verbatim && chars.peek() == Some(&'"') => {
                chars.next();
                out.push('"');
            }
            '{' | '}' if interpolated && chars.peek() == Some(&c) => {
                chars.next();
                out.push(c);
            }
            '\\' if !verbatim => escape(chars.next(), &mut out),
            c => out.push(c),
        }
    }
    out
}

/// `\n`, `\"` and the like after a backslash; an escape not known stays as written.
fn escape(c: Option<char>, out: &mut String) {
    match c {
        Some('n') => out.push('\n'),
        Some('r') => out.push('\r'),
        Some('t') => out.push('\t'),
        Some(e @ ('"' | '\'' | '\\')) => out.push(e),
        Some(e) => out.extend(['\\', e]),
        None => out.push('\\'),
    }
}
