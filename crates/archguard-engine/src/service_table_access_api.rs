//! Where a string literal is an SQL position (ADR 0012): the argument of a known SQL API
//! at the call's name position (the identifier before `(` after `.` or `new`, or after
//! `@` for an annotation, never a receiver or a variable), the `CommandText` assignment,
//! or a constant of the same file whose name is used in such a position. One
//! implementation for every language; each language hands it an [`Api`] table. Sources
//! of the names: see the ADR.
use super::access::{Outcome, Reader};
use std::collections::HashSet;

/// What an open bracket belongs to.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Frame {
    /// Any other bracket, brace or parenthesis.
    Other,
    /// An SQL API taking a plain string (Dapper, ADO.NET, EF Core `…Raw`; `{0}` placeholders).
    Raw,
    /// An SQL API taking `FormattableString`: the holes of `$"…"` are parameters.
    Param,
    /// A generic method name (`query`, `update`, `execute`): its literal counts only when it
    /// starts like a statement, so `map.update("key")` stays quiet.
    Weak,
    /// An annotation whose string (or string array, joined by spaces) is SQL (MyBatis).
    Annot,
    /// An annotation whose string is SQL only with `nativeQuery = true` (Spring Data JPA).
    Native,
    /// A call whose string is not SQL (JPQL): its literal is no candidate either.
    Skip,
    /// `String.format(…)` as the argument of an SQL API: the SQL is built at run time.
    Built,
    /// The `{…}` array of an annotation.
    Array,
}

impl Frame {
    /// The call passes its first argument on as SQL text.
    fn takes_sql(self) -> bool {
        matches!(self, Frame::Raw | Frame::Param | Frame::Weak | Frame::Annot)
    }
}

/// The names of the SQL APIs of one language.
pub(super) struct Api {
    /// Methods after `.` taking a plain SQL string.
    pub raw: &'static [&'static str],
    /// Methods after `.` taking `FormattableString`.
    pub param: &'static [&'static str],
    /// Generic method names ([`Frame::Weak`]) with the import prefixes of the API families
    /// that carry them: the name is an SQL position only in a file naming one of them.
    pub weak: &'static [(&'static str, &'static [&'static str])],
    /// Methods after `.` whose string is not SQL ([`Frame::Skip`]).
    pub skip: &'static [&'static str],
    /// Type names whose `new T(…)` takes the SQL first.
    pub commands: &'static [&'static str],
    /// Annotation names (after `@`) and their frame.
    pub annotations: &'static [(&'static str, Frame)],
    /// Receivers of `format(…)`: `String.format("…")` in an SQL argument is run-time building.
    pub formats: &'static [&'static str],
    /// Named arguments that carry the SQL.
    pub labels: &'static [&'static str],
    /// `CommandText = …` is an SQL position (ADO.NET).
    pub command_text: bool,
    /// Declarations read `name: Type = value` (Kotlin).
    pub typed: bool,
    /// `name = value` is a named argument of a call (Kotlin; annotation members always).
    pub named_eq: bool,
}

/// Dapper (`SqlMapper`) and EF Core `…Raw` methods; the SQL is the first argument (`sql`).
const RAW: &[&str] = &[
    "Query",
    "QueryAsync",
    "QueryFirst",
    "QueryFirstAsync",
    "QueryFirstOrDefault",
    "QueryFirstOrDefaultAsync",
    "QuerySingle",
    "QuerySingleAsync",
    "QuerySingleOrDefault",
    "QuerySingleOrDefaultAsync",
    "QueryMultiple",
    "QueryMultipleAsync",
    "QueryUnbufferedAsync",
    "Execute",
    "ExecuteAsync",
    "ExecuteScalar",
    "ExecuteScalarAsync",
    "ExecuteReader",
    "ExecuteReaderAsync",
    "FromSqlRaw",
    "SqlQueryRaw",
    "ExecuteSqlRaw",
    "ExecuteSqlRawAsync",
];
/// EF Core methods taking `FormattableString`.
const PARAM: &[&str] = &[
    "FromSql",
    "FromSqlInterpolated",
    "SqlQuery",
    "ExecuteSql",
    "ExecuteSqlAsync",
    "ExecuteSqlInterpolated",
    "ExecuteSqlInterpolatedAsync",
];
/// ADO.NET command types whose first constructor argument is the command text; each is
/// confirmed in the vendor documentation or source (see ADR 0012). No suffix pattern.
const COMMANDS: &[&str] = &[
    "SqlCommand",
    "OleDbCommand",
    "OdbcCommand",
    "NpgsqlCommand",
    "MySqlCommand",
    "SqliteCommand",
    "CommandDefinition",
];
/// Named arguments that carry the SQL (`sql`: Dapper, EF; `commandText`: `CommandDefinition`;
/// `cmdText`: `SqlCommand`).
const LABELS: &[&str] = &["sql", "commandText", "cmdText"];

/// The C# table.
pub(super) const CSHARP: Api = Api {
    raw: RAW,
    param: PARAM,
    weak: &[],
    skip: &[],
    commands: COMMANDS,
    annotations: &[],
    formats: &[],
    labels: LABELS,
    command_text: true,
    typed: false,
    named_eq: false,
};

fn is_word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

/// Index of the last byte before `end` that is no whitespace.
fn prev(b: &[u8], end: usize) -> Option<usize> {
    b[..end].iter().rposition(|c| !c.is_ascii_whitespace())
}

/// The identifier that ends at index `last` (inclusive) and where it starts.
fn word_ending(b: &[u8], last: usize) -> (&str, usize) {
    let mut start = last + 1;
    while start > 0 && is_word(b[start - 1]) {
        start -= 1;
    }
    (std::str::from_utf8(&b[start..=last]).unwrap_or(""), start)
}

/// What the bracket opened at `open` belongs to: a call of a known SQL API when the
/// identifier before it (after `.`, `new` or `@`, generic arguments skipped) is one.
pub(super) fn call_frame(api: &Api, b: &[u8], open: usize, weak_on: &[&str]) -> Frame {
    let Some(mut last) = prev(b, open) else {
        return Frame::Other;
    };
    if b[last] == b'>' {
        // `Query<Order>(`: skip the generic arguments, bounded.
        let mut depth = 0;
        let from = last.saturating_sub(256);
        let Some(lt) = b[from..=last].iter().rposition(|&c| {
            depth += i32::from(c == b'>') - i32::from(c == b'<');
            depth == 0
        }) else {
            return Frame::Other;
        };
        match prev(b, from + lt) {
            Some(p) => last = p,
            None => return Frame::Other,
        }
    }
    if !is_word(b[last]) {
        return Frame::Other;
    }
    let (name, start) = word_ending(b, last);
    let Some(before) = prev(b, start) else {
        return Frame::Other;
    };
    match b[before] {
        b'@' => api
            .annotations
            .iter()
            .find(|(n, _)| *n == name)
            .map_or(Frame::Other, |(_, f)| *f),
        b'.' => method_frame(api, b, before, name, weak_on),
        _ => {
            let is_new = is_word(b[before]) && word_ending(b, before).0 == "new";
            if is_new && api.commands.contains(&name) {
                Frame::Raw
            } else {
                Frame::Other
            }
        }
    }
}

/// `….name(` with the dot at `dot`.
fn method_frame(api: &Api, b: &[u8], dot: usize, name: &str, weak_on: &[&str]) -> Frame {
    if api.raw.contains(&name) {
        Frame::Raw
    } else if api.param.contains(&name) {
        Frame::Param
    } else if weak_on.contains(&name) {
        Frame::Weak
    } else if api.skip.contains(&name) {
        Frame::Skip
    } else if name == "format" && formats_here(api, b, dot) {
        Frame::Built
    } else {
        Frame::Other
    }
}

/// `String.format(` or `MessageFormat.format(` that is itself an argument: `(` before it.
fn formats_here(api: &Api, b: &[u8], dot: usize) -> bool {
    let Some(q) = prev(b, dot).filter(|&q| is_word(b[q])) else {
        return false;
    };
    let (qualifier, start) = word_ending(b, q);
    api.formats.contains(&qualifier) && prev(b, start).is_some_and(|p| b[p] == b'(')
}

/// How a string literal that starts at `start` is positioned.
pub(super) enum Lead {
    /// Argument of an SQL API (first argument, or a named one), or `CommandText = …`.
    Direct(Frame),
    /// Assigned to a name (constant, local, field, property): an SQL position when the
    /// name is used in one.
    Named(String),
    /// A piece of an annotation's string array.
    Part,
    Other,
}

pub(super) fn lead(api: &Api, b: &[u8], start: usize, top: Option<Frame>) -> Lead {
    let in_api = top.filter(|f| *f != Frame::Other);
    let Some(p) = prev(b, start) else {
        return Lead::Other;
    };
    match (b[p], in_api) {
        (b'{' | b',', Some(Frame::Array)) => Lead::Part,
        (b'(', Some(f)) => Lead::Direct(f),
        (b':', Some(f)) => match p.checked_sub(1).and_then(|e| prev(b, e + 1)) {
            Some(e) if is_word(b[e]) && api.labels.contains(&word_ending(b, e).0) => {
                Lead::Direct(f)
            }
            _ => Lead::Other,
        },
        (b'=', f) => match (assigned(api, b, p), f) {
            (Lead::Named(n), Some(f))
                if api.labels.contains(&n.as_str())
                    && (api.named_eq || matches!(f, Frame::Annot | Frame::Native)) =>
            {
                Lead::Direct(f)
            }
            (lead, _) => lead,
        },
        _ => Lead::Other,
    }
}

/// `name = <literal>`: the plain assignment of `name` (not `==`, `+=`, `=>` and the like).
fn assigned(api: &Api, b: &[u8], eq: usize) -> Lead {
    let operator = eq > 0 && b"=!<>+-*/%&|^?".contains(&b[eq - 1]);
    let Some(last) = prev(b, eq).filter(|&l| !operator && is_word(b[l])) else {
        return Lead::Other;
    };
    let (mut name, mut start) = word_ending(b, last);
    if api.typed
        && let Some(colon) = prev(b, start).filter(|&c| b[c] == b':')
        && let Some(l) = prev(b, colon).filter(|&l| is_word(b[l]))
    {
        // Kotlin `val sql: String = …`: the declared name, not its type.
        (name, start) = word_ending(b, l);
    }
    match name {
        // The documented `DbCommand.CommandText`: a member or an object initializer member.
        "CommandText"
            if api.command_text
                && prev(b, start).is_some_and(|p| matches!(b[p], b'.' | b'{' | b',')) =>
        {
            Lead::Direct(Frame::Raw)
        }
        "CommandText" if api.command_text => Lead::Other,
        "" => Lead::Other,
        name => Lead::Named(name.to_owned()),
    }
}

/// The name passed as the first (or `sql:`) argument at `from`, up to `,`, `)` or `;`:
/// `Queries.Sql` gives `Sql`.
pub(super) fn used_name<'a>(api: &Api, b: &'a [u8], from: usize) -> Option<&'a str> {
    let skip = |mut i: usize| {
        while b.get(i).is_some_and(u8::is_ascii_whitespace) {
            i += 1;
        }
        i
    };
    let mut i = skip(from);
    let mut end = i;
    while b.get(end).is_some_and(|&c| is_word(c)) {
        end += 1;
    }
    let label = api.labels.contains(&std::str::from_utf8(&b[i..end]).ok()?);
    let sep = if api.named_eq { b"=:".as_slice() } else { b":" };
    if label && b.get(skip(end)).is_some_and(|c| sep.contains(c)) {
        i = skip(skip(end) + 1);
    }
    let start = i;
    while b.get(i).is_some_and(|&c| is_word(c) || c == b'.') {
        i += 1;
    }
    let path = std::str::from_utf8(&b[start..i]).ok()?;
    let name = path
        .rsplit('.')
        .next()
        .filter(|n| n.starts_with(|c: char| c.is_alphabetic() || c == '_'))?;
    matches!(b.get(skip(i)), Some(b',' | b')' | b';')).then_some(name)
}

/// The `=` at `eq` assigns to `CommandText`.
fn assigns_command_text(api: &Api, b: &[u8], eq: usize) -> bool {
    !matches!(b.get(eq + 1), Some(b'=' | b'>')) && matches!(assigned(api, b, eq), Lead::Direct(_))
}

/// `nativeQuery = true` at the `=` at `eq`.
fn native_flag(b: &[u8], eq: usize) -> bool {
    let named = prev(b, eq).is_some_and(|l| word_ending(b, l).0 == "nativeQuery");
    let rest = b[eq + 1..].trim_ascii_start();
    named && rest.starts_with(b"true") && !rest.get(4).is_some_and(|&c| is_word(c))
}

/// A literal assigned to a name: an SQL position once the name is used in one.
pub(super) struct Pending {
    pub name: String,
    pub line: u32,
    pub outcome: Outcome,
}

/// The brackets of one file and the names that reach SQL positions.
pub(super) struct Positions {
    api: &'static Api,
    /// What each open bracket belongs to.
    stack: Vec<Frame>,
    pending: Vec<Pending>,
    used: HashSet<String>,
    /// Names of the open [`Frame::Native`] annotations (`@1`, `@2`, …).
    annots: Vec<String>,
    made: usize,
    /// Generic names that count in this file.
    weak_on: Vec<&'static str>,
}

impl Positions {
    /// `text` is the file: a generic name counts when it names an import prefix of its family.
    pub fn new(api: &'static Api, text: &str) -> Self {
        let weak_on = (api.weak.iter())
            .filter(|(_, prefixes)| prefixes.iter().any(|p| text.contains(p)))
            .map(|(name, _)| *name)
            .collect();
        Positions {
            api,
            stack: Vec::new(),
            pending: Vec::new(),
            used: HashSet::new(),
            annots: Vec::new(),
            made: 0,
            weak_on,
        }
    }

    /// Brackets keep the call stack; `(` of an SQL call and `CommandText =` name the
    /// constant that is passed on. The frame a closing bracket ends is returned.
    pub fn punctuation(&mut self, b: &[u8], i: usize) -> Option<Frame> {
        match b[i] {
            b'(' => self.open_call(b, i),
            b'{' => {
                let array = self.stack.last() == Some(&Frame::Annot)
                    && prev(b, i).is_some_and(|p| matches!(b[p], b'(' | b'='));
                self.stack
                    .push(if array { Frame::Array } else { Frame::Other });
            }
            b'[' => self.stack.push(Frame::Other),
            b')' | b'}' | b']' => {
                let closed = self.stack.pop();
                if closed == Some(Frame::Native) {
                    self.annots.pop();
                }
                return closed;
            }
            b'=' if assigns_command_text(self.api, b, i) => {
                if let Some(name) = used_name(self.api, b, i + 1) {
                    self.used.insert(name.to_owned());
                }
            }
            b'=' if self.stack.last() == Some(&Frame::Native) && native_flag(b, i) => {
                self.used.extend(self.annots.last().cloned());
            }
            _ => {}
        }
        None
    }

    fn open_call(&mut self, b: &[u8], i: usize) {
        let mut frame = call_frame(self.api, b, i, &self.weak_on);
        if frame == Frame::Built && !self.stack.last().is_some_and(|f| f.takes_sql()) {
            frame = Frame::Other;
        }
        if frame.takes_sql()
            && let Some(name) = used_name(self.api, b, i + 1)
        {
            self.used.insert(name.to_owned());
        }
        if frame == Frame::Native {
            self.made += 1;
            self.annots.push(format!("@{}", self.made));
        }
        self.stack.push(frame);
    }

    pub fn lead(&self, b: &[u8], start: usize) -> Lead {
        lead(self.api, b, start, self.stack.last().copied())
    }

    pub fn names(&mut self, name: String, line: u32, outcome: Outcome) {
        self.pending.push(Pending {
            name,
            line,
            outcome,
        });
    }

    /// A literal in the open [`Frame::Native`] annotation: SQL once it says `nativeQuery = true`.
    pub fn native(&mut self, line: u32, outcome: Outcome) {
        if let Some(name) = self.annots.last().cloned() {
            self.names(name, line, outcome);
        }
    }

    /// Named literals are SQL when their name was used in an SQL position, candidates else;
    /// annotation strings without `nativeQuery = true` are dropped.
    pub fn finish(self, reader: &mut Reader) {
        for p in self.pending {
            if self.used.contains(&p.name) {
                reader.apply(p.outcome, p.line);
            } else if !p.name.starts_with('@') {
                reader.candidate(p.outcome, p.line);
            }
        }
    }
}
