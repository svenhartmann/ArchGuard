//! Table reader for PHP (ticket 14, spec E9/E12): Doctrine entities (attribute and docblock
//! annotation), Eloquent models and Laravel migrations. Names, and the Doctrine schema when
//! declared; no columns. A default name (Doctrine naming strategy, Laravel's plural of the
//! class name) is project configuration or an inflector and is never guessed: a diagnostic.
//! Class names resolve through the file's `use` lines, so a lookalike class never matches.
use super::schema::{at, schema_at};
use super::sql_ddl::{Mention, Note, table};
use archguard_flow_common::lang_php::{self, Class};
use archguard_flow_common::lang_text::{
    ident_end, is_id, matching, matching_back, next_nonws, prev_nonws, prev_word,
};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

const ENTITY: &str = "Doctrine\\ORM\\Mapping\\Entity";
const TABLE: &str = "Doctrine\\ORM\\Mapping\\Table";
const INHERIT: &str = "Doctrine\\ORM\\Mapping\\InheritanceType";
const FACADE: &str = "Illuminate\\Support\\Facades\\Schema";
const MODELS: [&str; 3] = [
    "Illuminate\\Database\\Eloquent\\Model",
    "Illuminate\\Foundation\\Auth\\User",
    "Illuminate\\Database\\Eloquent\\Relations\\Pivot",
];
/// Longest annotation argument list read from a docblock.
const ANNOTATION_CAP: usize = 2000;

type Notes = Vec<(String, Note)>;

/// One file: the text, its mask (comments and string contents blanked, same offsets),
/// the offsets of its line starts, imports and namespace.
struct Cx<'a> {
    file: &'a str,
    text: &'a str,
    mask: String,
    starts: Vec<usize>,
    uses: BTreeMap<String, String>,
    ns: String,
}

impl Cx<'_> {
    fn line(&self, at: usize) -> u32 {
        self.starts.partition_point(|&s| s <= at) as u32
    }

    fn qualify(&self, name: &str) -> String {
        lang_php::qualify(name, &self.uses, &self.ns)
    }

    fn note(&self, notes: &mut Notes, at: usize, message: String) {
        let message = format!("line {}: {message}", self.line(at));
        notes.push((self.file.into(), Note { message, gap: true }));
    }
}

/// What a class declares through Doctrine mappings.
enum Claim {
    Entity,
    Inherit,
    Table(Decl),
}

/// A Doctrine `Table` mapping: `name` is `None` without a name argument, `Some(None)` for
/// one that is not a literal table name.
struct Decl {
    name: Option<Option<String>>,
    schema: Option<String>,
    line: u32,
    pointer: &'static str,
}

/// One `class` declaration (also one that is not closed: `class` is `None`).
struct Info<'a> {
    kw: usize,
    name: String,
    class: Option<&'a Class>,
    is_abstract: bool,
    parent: Option<String>,
    claims: Vec<Claim>,
}

/// Where the arguments of a mapping come from: attribute or docblock text.
struct Src<'a> {
    mask: &'a str,
    text: &'a str,
    base: usize,
    sep: u8,
    pointer: &'static str,
}

pub(super) fn read(file: &str, text: &str, found: &mut Vec<Mention>, notes: &mut Notes) {
    if ![
        "Doctrine",
        "Illuminate",
        "Schema::",
        "$table",
        "$fillable",
        "$guarded",
        "$casts",
    ]
    .iter()
    .any(|k| text.contains(k))
    {
        return;
    }
    let mask = lang_php::mask(text);
    let mut starts = vec![0];
    starts.extend(text.match_indices('\n').map(|(i, _)| i + 1));
    let classes = lang_php::classes(&mask);
    let cx = Cx {
        file,
        text,
        starts,
        uses: imports(&mask, &classes),
        ns: lang_php::namespace(&mask),
        mask,
    };
    let infos = infos(&cx, &classes);
    entities(&cx, &infos, found, notes);
    eloquent(&cx, &infos, found, notes);
    migrations(&cx, found, notes);
    unclosed(&cx, notes);
}

/// Top-level imports as alias to fully qualified name. Like `lang_php::uses`, but a `use`
/// inside a class body (trait use) is skipped by position and a statement is at most 8 KiB,
/// so a file of many imports or stray `use` words stays linear.
fn imports(mask: &str, classes: &[Class]) -> BTreeMap<String, String> {
    let (b, mut out, mut ci) = (mask.as_bytes(), BTreeMap::new(), 0);
    for k in lang_php::words(mask, 0..mask.len(), "use") {
        while ci < classes.len() && classes[ci].body.end <= k {
            ci += 1;
        }
        let lead = next_nonws(b, k + 3).filter(|&p| p > k + 3 && (is_id(b[p]) || b[p] == b'\\'));
        let end = b[k..].iter().take(8192).position(|&c| c == b';');
        let (Some(_), Some(end)) = (lead, end) else {
            continue;
        };
        if classes.get(ci).is_some_and(|c| c.body.contains(&k)) {
            continue;
        }
        let text = mask[k + 3..k + end].trim();
        if text.starts_with("function ") || text.starts_with("const ") {
            continue;
        }
        let (base, items) = match (text.find('{'), text.rfind('}')) {
            (Some(o), Some(z)) if o < z => (&text[..o], &text[o + 1..z]),
            _ => ("", text),
        };
        for item in items.split(',').map(str::trim).filter(|i| !i.is_empty()) {
            let (path, alias) = match item.split_once(" as ") {
                Some((p, a)) => (p.trim(), a.trim()),
                None => (item, item.rsplit('\\').next().unwrap_or(item)),
            };
            let full = format!("{base}{path}");
            out.insert(alias.into(), full.trim_start_matches('\\').into());
        }
    }
    out
}

/// Every `class` declaration with the mappings written directly above it.
fn infos<'a>(cx: &Cx, classes: &'a [Class]) -> Vec<Info<'a>> {
    let by_at: BTreeMap<usize, &Class> = classes.iter().map(|c| (c.at, c)).collect();
    let b = cx.mask.as_bytes();
    let mut out = vec![];
    for kw in lang_php::words(&cx.mask, 0..b.len(), "class") {
        let Some(name_at) = next_nonws(b, kw + 5) else {
            continue;
        };
        let end = ident_end(b, name_at);
        if end == name_at || prev_word(&cx.mask, kw) == "new" {
            continue;
        }
        let (mut start, mut is_abstract) = (kw, false);
        for _ in 0..4 {
            let w = prev_word(&cx.mask, start);
            if !matches!(w, "final" | "abstract" | "readonly") {
                break;
            }
            is_abstract |= w == "abstract";
            start = at(&cx.mask, w);
        }
        let class = by_at.get(&name_at).copied();
        let header = class.map_or_else(
            || {
                let stop = b[end..]
                    .iter()
                    .take(512)
                    .position(|&c| matches!(c, b'{' | b';'));
                end..end + stop.unwrap_or(b.len().min(end + 512) - end)
            },
            |c| c.header.clone(),
        );
        let mut claims = vec![];
        let (groups, doc) = preceding(cx, start);
        groups
            .into_iter()
            .for_each(|g| attribute_claims(cx, g, &mut claims));
        doc.into_iter().for_each(|d| doc_claims(cx, d, &mut claims));
        out.push(Info {
            kw,
            name: cx.mask[name_at..end].into(),
            class,
            is_abstract,
            parent: parent(&String::from_utf8_lossy(&b[header])),
            claims,
        });
    }
    out
}

/// `extends X` of a class header.
fn parent(header: &str) -> Option<String> {
    let mut words = header.split_whitespace();
    words.find(|w| *w == "extends")?;
    words.next().map(|w| w.trim_end_matches(',').into())
}

/// The attribute groups (`#[..]`) and the docblock directly above the class at `start`.
/// Each hop goes back over one token, so the walk is as long as what it reads.
fn preceding(cx: &Cx, mut pos: usize) -> (Vec<Range<usize>>, Option<Range<usize>>) {
    let b = cx.mask.as_bytes();
    let (mut groups, mut doc) = (vec![], None);
    while let Some(p) = prev_nonws(b, pos) {
        let gap = &cx.text[p + 1..pos];
        if doc.is_none()
            && let Some(s) = gap.rfind("/**")
            && let Some(e) = gap[s..].find("*/")
        {
            doc = Some(p + 1 + s..p + 1 + s + e + 2);
        }
        let open = (b[p] == b']').then(|| matching_back(b, p)).flatten();
        match open.filter(|&o| o > 0 && b[o - 1] == b'#') {
            Some(o) => {
                groups.push(o - 1..p + 1);
                pos = o - 1;
            }
            None => break,
        }
    }
    (groups, doc)
}

fn claim(fqn: &str, decl: impl FnOnce() -> Decl) -> Option<Claim> {
    match fqn {
        ENTITY => Some(Claim::Entity),
        INHERIT => Some(Claim::Inherit),
        TABLE => Some(Claim::Table(decl())),
        _ => None,
    }
}

fn attribute_claims(cx: &Cx, group: Range<usize>, out: &mut Vec<Claim>) {
    let Some((items, _)) = lang_php::args(&cx.mask, group.start + 1) else {
        return;
    };
    let b = cx.mask.as_bytes();
    let src = Src {
        mask: &cx.mask,
        text: cx.text,
        base: 0,
        sep: b':',
        pointer: "#[Table]",
    };
    for r in items {
        let end = path_end(b, r.start);
        let open = next_nonws(b, end).filter(|&p| p < r.end && b[p] == b'(');
        let fqn = cx.qualify(&cx.mask[r.start..end]);
        out.extend(claim(&fqn, || decl(cx, &src, open, r.start)));
    }
}

fn path_end(b: &[u8], from: usize) -> usize {
    b[from..]
        .iter()
        .position(|&c| !(is_id(c) || c == b'\\'))
        .map_or(b.len(), |p| from + p)
}

/// The annotations of a docblock: `@ORM\Entity`, `@ORM\Table(name="x")`.
fn doc_claims(cx: &Cx, doc: Range<usize>, out: &mut Vec<Claim>) {
    // Line-leading `*` blanked (same length) so a wrapped argument list stays one list.
    let mut clean = String::with_capacity(doc.len());
    for l in cx.text[doc.clone()].split_inclusive('\n') {
        let t = l.trim_start();
        match t.strip_prefix('*').filter(|r| !r.starts_with('/')) {
            Some(rest) => {
                clean.push_str(&l[..l.len() - t.len()]);
                clean.push(' ');
                clean.push_str(rest);
            }
            None => clean.push_str(l),
        }
    }
    let b = clean.as_bytes();
    for (i, _) in clean.match_indices('@') {
        if i > 0 && is_id(b[i - 1]) {
            continue;
        }
        let end = path_end(b, i + 1);
        let fqn = cx.qualify(&clean[i + 1..end]);
        let paren = (b.get(end) == Some(&b'(')).then_some(end);
        let decl = || {
            let mut stop = clean.len().min(end + ANNOTATION_CAP);
            while !clean.is_char_boundary(stop) {
                stop -= 1;
            }
            let snippet = &clean[end.min(stop)..stop];
            let mask = lang_php::mask(snippet);
            let src = Src {
                mask: &mask,
                text: snippet,
                base: doc.start + end,
                sep: b'=',
                pointer: "@Table",
            };
            decl(cx, &src, paren.map(|_| 0), doc.start + i)
        };
        out.extend(claim(&fqn, decl));
    }
}

/// The `name` and `schema` of a `Table` mapping whose argument list opens at `open`.
fn decl(cx: &Cx, src: &Src, open: Option<usize>, at: usize) -> Decl {
    let name = open.and_then(|o| named(src.mask, o, "name", src.sep));
    let line = cx.line(name.as_ref().map_or(at, |n| src.base + n.0));
    Decl {
        name: name.map(|(_, r)| lang_php::literal(&src.text[r]).and_then(|v| table(&v))),
        schema: open.and_then(|o| schema_at(src.mask, src.text, o, false)),
        line,
        pointer: src.pointer,
    }
}

/// Offset of the key and range of the value of the argument `key` (`key: v` or `key = v`)
/// in the list opened at `open`.
fn named(mask: &str, open: usize, key: &str, sep: u8) -> Option<(usize, Range<usize>)> {
    let b = mask.as_bytes();
    let (items, _) = lang_php::args(mask, open)?;
    items.into_iter().find_map(|r| {
        let end = ident_end(b, r.start);
        let p = next_nonws(b, end).filter(|&p| p < r.end)?;
        let single = !matches!(b.get(p + 1), Some(b':' | b'=' | b'>'));
        (&mask[r.start..end] == key && b[p] == sep && single)
            .then(|| (r.start, lang_php::trim(mask, p + 1..r.end)))
    })
}

fn entities(cx: &Cx, infos: &[Info], found: &mut Vec<Mention>, notes: &mut Notes) {
    let roots: BTreeSet<&str> = (infos.iter())
        .filter(|i| i.claims.iter().any(|c| matches!(c, Claim::Inherit)))
        .map(|i| i.name.as_str())
        .collect();
    for i in infos
        .iter()
        .filter(|i| i.claims.iter().any(|c| matches!(c, Claim::Entity)))
    {
        let name = &i.name;
        if i.class.is_none() {
            let msg = format!("Doctrine entity {name} is not closed; its table is not read.");
            cx.note(notes, i.kw, msg);
            continue;
        }
        let decl = i.claims.iter().find_map(|c| match c {
            Claim::Table(d) => Some(d),
            _ => None,
        });
        let child = i.parent.as_deref().is_some_and(|p| roots.contains(p));
        match decl {
            Some(Decl {
                name: Some(n),
                schema,
                line,
                pointer,
            }) => found.push(Mention {
                name: n.clone(),
                schema: schema.clone(),
                line: *line,
                pointer,
                description: "Doctrine mapping names the table.",
            }),
            None if child => {}
            _ => {
                let msg = format!(
                    "Doctrine entity {name} has no table name in its mapping; the naming strategy (or single-table inheritance) is project configuration, so the table is not read."
                );
                cx.note(notes, i.kw, msg);
            }
        }
    }
}

enum Base {
    Model,
    Local,
    Other,
}

fn eloquent(cx: &Cx, infos: &[Info], found: &mut Vec<Mention>, notes: &mut Notes) {
    let ns = |n: &str| match cx.ns.is_empty() {
        true => n.to_owned(),
        false => format!("{}\\{n}", cx.ns),
    };
    let by_fq: BTreeMap<String, &Info> = infos.iter().map(|i| (ns(&i.name), i)).collect();
    for i in infos {
        let (base, inherits) = lineage(cx, &by_fq, i);
        let name = &i.name;
        let Some(c) = i.class else {
            if matches!(base, Base::Model) {
                cx.note(
                    notes,
                    i.kw,
                    format!("Eloquent model {name} is not closed; its table is not read."),
                );
            }
            continue;
        };
        match (base, prop(cx, c, "$table")) {
            (Base::Model, Some((k, Some(r)))) => found.push(Mention {
                name: lang_php::literal(&cx.text[r]).and_then(|v| table(&v)),
                line: cx.line(k),
                pointer: "$table",
                description: "Eloquent model property names the table.",
                schema: None,
            }),
            (Base::Model, _) if i.is_abstract || inherits => {}
            (Base::Model, _) => cx.note(notes, i.kw, format!(
                "Eloquent model {name} has no $table; Laravel derives the name by pluralising the class name, which is not read, so the table is not read.")),
            (Base::Local, _) if mapped_in_app(cx, c) => cx.note(notes, i.kw, format!(
                "Class {name} looks like an Eloquent model but extends a class of this project from another file; its table is not read.")),
            _ => {}
        }
    }
}

/// The model class (or a class of this project's namespace, or other) a class derives
/// from, and whether an ancestor in this file declares `$table`.
fn lineage(cx: &Cx, by_fq: &BTreeMap<String, &Info>, i: &Info) -> (Base, bool) {
    let (mut cur, mut inherits) = (i, false);
    for _ in 0..32 {
        let Some(p) = &cur.parent else {
            break;
        };
        let fq = cx.qualify(p);
        if MODELS.contains(&fq.as_str()) {
            return (Base::Model, inherits);
        }
        let Some(next) = by_fq.get(&fq) else {
            let root = |s: &str| s.split('\\').next().unwrap_or("").to_owned();
            let local = match cx.ns.is_empty() {
                true => !fq.contains('\\'),
                false => root(&fq) == root(&cx.ns),
            };
            return (if local { Base::Local } else { Base::Other }, inherits);
        };
        cur = next;
        inherits |= cur.class.is_some_and(|c| prop(cx, c, "$table").is_some());
    }
    (Base::Other, inherits)
}

/// A class under `app/` that declares a model-only property.
fn mapped_in_app(cx: &Cx, c: &Class) -> bool {
    let under_app = cx.file.starts_with("app/") || cx.file.contains("/app/");
    under_app
        && ["$table", "$fillable", "$guarded", "$casts"]
            .iter()
            .any(|n| prop(cx, c, n).is_some())
}

/// The class property `name` (at the class level, not in a method): offset, and the range
/// of its default value.
fn prop(cx: &Cx, c: &Class, name: &str) -> Option<(usize, Option<Range<usize>>)> {
    let b = cx.mask.as_bytes();
    lang_php::words(&cx.mask, c.body.clone(), name)
        .into_iter()
        .find_map(|k| {
            let idx = c.methods.partition_point(|m| m.at <= k);
            let in_method = idx > 0 && {
                let m = &c.methods[idx - 1];
                k <= m.body.as_ref().map_or(m.params.end, |r| r.end)
            };
            let p = next_nonws(b, k + name.len()).filter(|_| !in_method)?;
            match b[p] {
                b'=' if b.get(p + 1) != Some(&b'=') => {
                    Some((k, Some(p + 1..lang_php::statement_end(&cx.mask, p + 1))))
                }
                b';' => Some((k, None)),
                _ => None,
            }
        })
}

/// `Schema::create('x', ..)`, `table`, `drop`, `dropIfExists`, `rename('a', 'b')`, also after
/// `Schema::connection('c')->`. Evidence is the facade import (any alias) or `\Schema::`.
fn migrations(cx: &Cx, found: &mut Vec<Mention>, notes: &mut Notes) {
    let b = cx.mask.as_bytes();
    let mut names: BTreeSet<&str> = (cx.uses.iter())
        .filter(|(_, v)| *v == FACADE)
        .map(|(k, _)| k.as_str())
        .collect();
    names.insert("Schema");
    let full = format!("\\{}", &FACADE[..FACADE.len() - 6]);
    for name in names {
        for k in lang_php::words(&cx.mask, 0..b.len(), name) {
            let start = (0..k)
                .rev()
                .take_while(|&j| is_id(b[j]) || b[j] == b'\\')
                .last();
            let facade = match start.map_or("", |s| &cx.mask[s..k]) {
                "" => cx.uses.get(name).is_some_and(|v| v == FACADE),
                "\\" => name == "Schema",
                p => p == full,
            };
            let sep =
                next_nonws(b, k + name.len()).filter(|&p| facade && b[p..].starts_with(b"::"));
            match sep.and_then(|p| migration_call(cx, p + 2)) {
                Some(Ok(call)) => found.extend(call.tables.into_iter().map(|(name, at)| Mention {
                    name,
                    schema: None,
                    line: cx.line(at),
                    pointer: call.pointer,
                    description: "Laravel migration names the table.",
                })),
                Some(Err(at)) => {
                    let msg = "Schema call is not closed; the tables it names are not read.";
                    cx.note(notes, at, msg.into());
                    return;
                }
                None => {}
            }
        }
    }
}

/// The tables a `Schema` method call names: each name (`None` when the argument is not a
/// literal) with the offset of its argument.
struct Call {
    pointer: &'static str,
    tables: Vec<(Option<String>, usize)>,
}

/// The call at `from` (after `Schema::`); `Err(offset)` when its argument list does not close.
fn migration_call(cx: &Cx, from: usize) -> Option<Result<Call, usize>> {
    let b = cx.mask.as_bytes();
    let head = |from: usize| {
        let s = next_nonws(b, from)?;
        let e = ident_end(b, s);
        Some((s, e, next_nonws(b, e).filter(|&o| b[o] == b'(')?))
    };
    let (mut s, mut e, mut open) = head(from)?;
    if &cx.mask[s..e] == "connection" {
        let Some(close) = matching(b, open) else {
            return Some(Err(s));
        };
        let arrow = next_nonws(b, close + 1).filter(|&a| b[a..].starts_with(b"->"))?;
        (s, e, open) = head(arrow + 2)?;
    }
    let (pointer, count) = match &cx.mask[s..e] {
        "create" => ("Schema::create", 1),
        "table" => ("Schema::table", 1),
        "drop" => ("Schema::drop", 1),
        "dropIfExists" => ("Schema::dropIfExists", 1),
        "rename" => ("Schema::rename", 2),
        _ => return None,
    };
    let Some((items, _)) = lang_php::args(&cx.mask, open) else {
        return Some(Err(s));
    };
    let tables = (0..count)
        .map(|i| {
            let r = items.get(i);
            let name = r.and_then(|r| lang_php::literal(&cx.text[r.clone()]));
            (name.and_then(|v| table(&v)), r.map_or(open, |r| r.start))
        })
        .collect();
    Some(Ok(Call { pointer, tables }))
}

/// An attribute or docblock of a file with Doctrine mappings that never closes: the class
/// below it is hidden from the reader.
fn unclosed(cx: &Cx, notes: &mut Notes) {
    if !cx
        .uses
        .values()
        .any(|v| v.starts_with("Doctrine\\ORM\\Mapping"))
    {
        return;
    }
    let mut from = 0;
    while let Some(p) = cx.mask[from..].find("#[").map(|p| p + from) {
        if matching(cx.mask.as_bytes(), p + 1).is_none() {
            let msg = "Attribute is not closed; the class below it is not read.";
            cx.note(notes, p, msg.into());
            break;
        }
        from = p + 2;
    }
    let open = cx.text.rfind("/*");
    let tail = open.map(|o| &cx.text[o..]).unwrap_or("");
    if open > cx.text.rfind("*/") && (tail.contains("Entity") || tail.contains("Table")) {
        let msg = "Docblock is not closed; the class below it is not read.";
        cx.note(notes, open.unwrap_or(0), msg.into());
    }
}
