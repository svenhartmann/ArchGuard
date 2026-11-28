//! SQL string literals in C# (ADR 0012): regular, verbatim (`@"…"`), raw (`"""…"""`) and
//! interpolated (`$"…"`) strings, read in one pass with the comment and string state of
//! the shared C# lexer. Strings with holes, `+` pieces and format or builder fragments
//! are diagnostics, never tables.
use super::access::{Accesses, MAX_LITERAL_BYTES, Reader};
use super::sql_ddl::{Dialect, Note};
use archguard_flow_common::lang_csharp::{Token, token_at};

/// The accesses and diagnostics of the string literals of one C# file.
pub(super) fn read(
    file: &str,
    text: &str,
    dialect: Dialect,
    found: &mut Accesses,
    notes: &mut Vec<(String, Note)>,
) {
    let b = text.as_bytes();
    let mut reader = Reader::new(file, dialect, found, notes);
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
            blank = c == b'\n' || (blank && c.is_ascii_whitespace());
            i += 1;
            continue;
        };
        blank = false;
        if kind == Token::Literal && c == b'"' {
            line += b[counted..i].iter().filter(|&&c| c == b'\n').count() as u32;
            counted = i;
            if let Some(content) = text.get(from..to.min(b.len())) {
                literal(&mut reader, b, i, content, line);
            }
        }
        i = next.max(i + 1);
    }
}

fn literal(reader: &mut Reader, b: &[u8], at: usize, content: &str, line: u32) {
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
    let before = b[..start].trim_ascii_end();
    let call = [
        b"Append(".as_slice(),
        b"AppendLine(",
        b"AppendFormat(",
        b"Format(",
        b"Concat(",
        b"Join(",
    ]
    .iter()
    .any(|c| before.ends_with(c));
    let concat = before.ends_with(b"+")
        || b[to_end(b, at, quotes, content)..]
            .trim_ascii_start()
            .starts_with(b"+");
    if content.len() > MAX_LITERAL_BYTES {
        return reader.literal(content, line, call);
    }
    if dollars > 0 && has_hole(content, dollars, raw) {
        return reader.built(content, line);
    }
    let text = decode(content, dollars > 0, raw, verbatim);
    if concat || (call && format_hole(&text)) {
        return reader.built(&text, line);
    }
    reader.literal(&text, line, call);
}

/// Offset just after the closing quotes of the literal whose quotes start at `at`.
fn to_end(b: &[u8], at: usize, quotes: usize, content: &str) -> usize {
    let from = if quotes >= 3 { at + quotes } else { at + 1 };
    let close = if quotes >= 3 { quotes } else { 1 };
    (from + content.len() + close).min(b.len())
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

/// `{0}` or `{1:d}`: a placeholder of `string.Format`.
fn format_hole(text: &str) -> bool {
    text.as_bytes()
        .windows(2)
        .any(|w| w[0] == b'{' && w[1].is_ascii_digit())
}

/// The text the literal denotes: escapes and doubled quotes and braces resolved.
fn decode(content: &str, interpolated: bool, raw: bool, verbatim: bool) -> String {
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
