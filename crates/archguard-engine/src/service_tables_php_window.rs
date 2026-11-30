//! The 512-byte windows of the PHP reader and the diagnostics that name them (ticket 15, E12).
use archguard_flow_common::lang_php;
use archguard_flow_common::lang_text::next_nonws;
use std::ops::Range;

/// A class that did not close: its header ran past the window, or the file ended.
pub(super) fn not_closed(what: &str, long_header: bool) -> String {
    match long_header {
        true => format!(
            "{what} has a class header longer than 512 bytes before its `{{`; its table is not read."
        ),
        false => format!("{what} is not closed; its table is not read."),
    }
}

/// A class with model evidence and a base that is neither Eloquent's nor the project's:
/// `$fillable`/`$guarded`, or `$table` on a base whose last segment ends with `Model`
/// (Livewire and form classes carry a `$table` too and are no models).
pub(super) fn vendor_base(
    name: &str,
    base: &str,
    extends: bool,
    props: [bool; 3],
) -> Option<String> {
    let [table, fillable, guarded] = props;
    let last = base.rsplit('\\').next().unwrap_or("");
    let model = fillable || guarded || (table && last.ends_with("Model"));
    (extends && model).then(|| format!("Class {name} declares model properties, but its base class {base} is not known (not Eloquent's Model, not a class of this project); its table is not read."))
}

/// The first `count` arguments of the call opened at `open`, read in a window of 512 bytes:
/// a table name is short. An argument the window cuts is the last range (empty), with its
/// offset and why it was cut. Never walks to the closing parenthesis.
pub(super) fn head_args(
    mask: &str,
    open: usize,
    count: usize,
) -> (Vec<Range<usize>>, Option<(usize, &'static str)>) {
    let b = mask.as_bytes();
    let mut lim = (open + 1 + 512).min(b.len());
    while !mask.is_char_boundary(lim) {
        lim -= 1;
    }
    let (mut out, mut depth, mut start) = (vec![], 0i32, open + 1);
    for (k, &c) in b.iter().enumerate().take(lim).skip(open + 1) {
        match c {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' if depth > 0 => depth -= 1,
            b',' | b')' | b']' | b'}' => {
                out.push(lang_php::trim(mask, start..k));
                start = k + 1;
                if out.len() == count || c != b',' {
                    return (out, None);
                }
            }
            _ => {}
        }
    }
    out.push(start..start);
    let why = match next_nonws(b, start).is_none_or(|p| p >= lim) {
        true => "starts after 512 bytes",
        false => "is longer than 512 bytes",
    };
    (out, (lim < b.len()).then_some((start, why)))
}
