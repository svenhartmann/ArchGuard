//! Where a C# string literal is an SQL position (ADR 0012): the argument of a known SQL API
//! at the call's name position (the identifier before `(` after `.` or `new`, never a
//! receiver or a variable), the `CommandText` assignment, or a constant of the same file
//! whose name is used in such a position. Sources of the names: see the ADR.

/// What an open bracket belongs to.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Frame {
    /// Any other bracket, brace or parenthesis.
    Other,
    /// An SQL API taking a plain string (Dapper, ADO.NET, EF Core `…Raw`; `{0}` placeholders).
    Raw,
    /// An SQL API taking `FormattableString`: the holes of `$"…"` are parameters.
    Param,
}

/// Dapper (`SqlMapper`) and EF Core `…Raw` methods; the SQL is the first argument (`sql`).
const RAW: [&str; 23] = [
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
const PARAM: [&str; 7] = [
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
const COMMANDS: [&str; 7] = [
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
const LABELS: [&str; 3] = ["sql", "commandText", "cmdText"];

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
/// identifier before it (after `.` or `new`, generic arguments skipped) is one.
pub(super) fn call_frame(b: &[u8], open: usize) -> Frame {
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
    if b[before] == b'.' {
        return if RAW.contains(&name) {
            Frame::Raw
        } else if PARAM.contains(&name) {
            Frame::Param
        } else {
            Frame::Other
        };
    }
    let is_new = is_word(b[before]) && word_ending(b, before).0 == "new";
    if is_new && COMMANDS.contains(&name) {
        Frame::Raw
    } else {
        Frame::Other
    }
}

/// How a string literal that starts at `start` is positioned.
pub(super) enum Lead {
    /// Argument of an SQL API (first argument, or a named one), or `CommandText = …`.
    Direct(Frame),
    /// Assigned to a name (constant, local, field, property): an SQL position when the
    /// name is used in one.
    Named(String),
    Other,
}

pub(super) fn lead(b: &[u8], start: usize, top: Option<Frame>) -> Lead {
    let api = top.filter(|f| *f != Frame::Other);
    let Some(p) = prev(b, start) else {
        return Lead::Other;
    };
    match (b[p], api) {
        (b'(', Some(f)) => Lead::Direct(f),
        (b':', Some(f)) => match p.checked_sub(1).and_then(|e| prev(b, e + 1)) {
            Some(e) if is_word(b[e]) && LABELS.contains(&word_ending(b, e).0) => Lead::Direct(f),
            _ => Lead::Other,
        },
        (b'=', _) => assigned(b, p),
        _ => Lead::Other,
    }
}

/// `name = <literal>`: the plain assignment of `name` (not `==`, `+=`, `=>` and the like).
fn assigned(b: &[u8], eq: usize) -> Lead {
    let operator = eq > 0 && b"=!<>+-*/%&|^?".contains(&b[eq - 1]);
    let Some(last) = prev(b, eq).filter(|_| !operator && is_word_at(b, eq)) else {
        return Lead::Other;
    };
    let (name, start) = word_ending(b, last);
    match name {
        // The documented `DbCommand.CommandText`: a member or an object initializer member.
        "CommandText" if prev(b, start).is_some_and(|p| matches!(b[p], b'.' | b'{' | b',')) => {
            Lead::Direct(Frame::Raw)
        }
        "CommandText" | "" => Lead::Other,
        name => Lead::Named(name.to_owned()),
    }
}

fn is_word_at(b: &[u8], eq: usize) -> bool {
    prev(b, eq).is_some_and(|l| is_word(b[l]))
}

/// The name passed as the first (or `sql:`) argument at `from`, up to `,`, `)` or `;`:
/// `Queries.Sql` gives `Sql`.
pub(super) fn used_name(b: &[u8], from: usize) -> Option<&str> {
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
    if b.get(skip(end)) == Some(&b':') && LABELS.contains(&std::str::from_utf8(&b[i..end]).ok()?) {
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
pub(super) fn assigns_command_text(b: &[u8], eq: usize) -> bool {
    !matches!(b.get(eq + 1), Some(b'=' | b'>')) && matches!(assigned(b, eq), Lead::Direct(_))
}
