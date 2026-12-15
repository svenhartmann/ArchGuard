//! Rust visibility scanner with lexical shielding. Rust imports are
//! resolved by the engine from syntax trees and Cargo manifests, so the
//! registered extractor reports no imports or declarations of its own;
//! strings, nested comments and raw-string bodies never create symbols.

use crate::extract::{Extraction, Extractor};
use crate::ident::first_identifier_with_dollar;
use crate::walk::Lang;

/// Rust scanner (T08), registered so the walk keeps Rust files.
///
/// [`Extractor::extract`] returns an empty [`Extraction`]: the engine reads
/// `use` and `mod` items itself from syntax trees, which a line scan cannot
/// match (multi-line groups, cfg, workspace crates). The Rust hierarchy is
/// path-derived, so there are no [`Extraction::declarations`] either.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RustExtractor;

impl Extractor for RustExtractor {
    fn lang(&self) -> Lang {
        Lang::Rust
    }

    fn extract(&self, _rel_path: &str, _content: &str) -> Extraction {
        Extraction::default()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RustVis {
    Private,
    CrateInternal,
    Exported,
}

/// Strip leading `pub` / `pub(...)` visibility prefix; returns `None` on malformed `pub(`.
fn strip_rust_vis(line: &str) -> Option<(RustVis, &str)> {
    let Some(after) = strip_word(line, "pub") else {
        return Some((RustVis::Private, line));
    };
    if !after.starts_with('(') {
        return Some((RustVis::Exported, after));
    }
    let close = after.find(')')?;
    Some((RustVis::CrateInternal, after[close + 1..].trim_start()))
}

/// Exported / crate-internal / file-private symbol split of one file (WP-02).
///
/// Rule: `pub` → exported, `pub(...)` → crate-internal, private declarations → internal.
/// Plain private `use` statements are imports, not declarations owned by the file.
pub fn scan_visibility(content: &str) -> archguard_core::Visibility {
    let clean = crate::lex::code_only(content, crate::lex::Flavor::Rust);
    let mut visibility = archguard_core::Visibility::default();
    for raw in clean.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("//") || line.starts_with("/*") {
            continue;
        }
        let Some((vis, mut rest)) = strip_rust_vis(line) else {
            continue;
        };
        while let Some(after) = ["unsafe", "default", "async", "extern"]
            .into_iter()
            .find_map(|prefix| strip_word(rest, prefix))
        {
            rest = after;
        }
        if let Some(after) = strip_word(rest, "const")
            && after.starts_with("fn ")
        {
            rest = after;
        }
        record_rust_item(rest, vis, &mut visibility);
    }
    visibility
}

fn record_rust_item(rest: &str, vis: RustVis, visibility: &mut archguard_core::Visibility) {
    for keyword in [
        "fn", "struct", "enum", "trait", "const", "static", "type", "mod", "use", "union",
    ] {
        let Some(after) = strip_word(rest, keyword) else {
            continue;
        };
        if keyword == "use" && vis == RustVis::Private {
            break;
        }
        let name = if keyword == "use" {
            let tail = after.split(';').next().unwrap_or(after);
            let tail = tail
                .rsplit_once(" as ")
                .map(|(_, alias)| alias)
                .unwrap_or(tail.rsplit("::").next().unwrap_or(tail));
            first_identifier_with_dollar(tail)
        } else {
            first_identifier_with_dollar(after)
        };
        if let Some(name) = name {
            match vis {
                RustVis::Exported => visibility.exported.insert(name),
                RustVis::CrateInternal => visibility.crate_internal.insert(name),
                RustVis::Private => visibility.internal.insert(name),
            };
        }
        break;
    }
}

/// The rest of the line after `keyword`, only when it is a whole word.
// Own copy, not crate::ident: the keyword may touch punctuation (`pub(crate)`) or end the line.
fn strip_word<'a>(line: &'a str, keyword: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(keyword)?;
    (!rest
        .chars()
        .next()
        .is_some_and(|c| c.is_alphanumeric() || c == '_'))
    .then_some(rest.trim_start())
}

#[cfg(test)]
mod visibility_tests {
    use super::*;

    #[test]
    fn pub_declarations_are_exported() {
        let source = "pub fn run() {}\npub struct Config;\npub(crate) fn helper() {}\npub trait Runner {}\nfn secret() {}\nstruct Impl;\n";
        let visibility = scan_visibility(source);
        assert!(visibility.exported.contains("run"));
        assert!(visibility.exported.contains("Config"));
        assert!(visibility.exported.contains("Runner"));
        assert!(
            visibility.crate_internal.contains("helper"),
            "pub(...) is crate-visible"
        );
        assert!(!visibility.internal.contains("helper"));
        assert!(visibility.internal.contains("secret"));
        assert!(visibility.internal.contains("Impl"));
        assert_eq!(visibility.exported.len(), 3, "{:?}", visibility.exported);
    }

    #[test]
    fn unsafe_and_doc_comments_do_not_disturb() {
        let source = "/// docs\n// comment\npub unsafe fn ffi() {}\nunsafe fn raw() {}\n";
        let visibility = scan_visibility(source);
        assert!(visibility.exported.contains("ffi"));
        assert!(visibility.internal.contains("raw"));
    }

    #[test]
    fn use_re_exports_publish_the_last_segment_or_alias() {
        let visibility = scan_visibility(
            "pub use crate::thing::Thing;\npub use crate::a::b as c;\npub(crate) use crate::mid::Mid;\nuse crate::other;\n",
        );
        assert!(visibility.exported.contains("Thing"));
        assert!(
            visibility.exported.contains("c"),
            "the `as` alias is published"
        );
        assert!(visibility.crate_internal.contains("Mid"));
        assert!(!visibility.internal.contains("other"));
        assert!(
            !visibility.exported.contains("crate"),
            "the path root is not a symbol: {:?}",
            visibility.exported
        );
    }

    #[test]
    fn private_use_imports_do_not_pollute_internal_symbols() {
        let visibility = scan_visibility(
            "use std::collections::BTreeMap;\nuse crate::other::Helper;\nfn real_private() {}\n",
        );
        assert!(
            !visibility.internal.contains("BTreeMap"),
            "imported std type is not a private symbol of this file"
        );
        assert!(
            !visibility.internal.contains("Helper"),
            "private `use` import is not an internal declaration"
        );
        assert!(visibility.internal.contains("real_private"));
    }

    #[test]
    fn trait_impl_and_trait_definition_methods_are_not_internal() {
        let source = r##"
pub struct Settings {
    pub name: String,
}

impl Default for Settings {
    fn default() -> Self {
        let brace_in_str = "opening { brace in string";
        let raw_brace = r#"another { brace in raw string"#;
        // comment with { and } braces
        /* block comment with { nested /* { */ braces */
        if !brace_in_str.is_empty() && !raw_brace.is_empty() {
            let nested = { 1usize };
            let _ = nested;
        }
        Self { name: String::new() }
    }
}

pub trait MyTrait {
    fn do_work(&self);
    fn default_impl(&self) {
        let s = "{ still inside trait }";
        let _ = s;
    }
}

trait PrivateTrait {
    fn hidden_contract(&self);
}
"##;
        let visibility = scan_visibility(source);
        assert!(visibility.exported.contains("Settings"));
        assert!(visibility.exported.contains("MyTrait"));
        assert!(visibility.internal.contains("PrivateTrait"));
        assert!(
            !visibility.internal.contains("default"),
            "impl Trait method `default` must not be internal: {:?}",
            visibility.internal
        );
        assert!(
            !visibility.internal.contains("do_work"),
            "trait required method must not be internal: {:?}",
            visibility.internal
        );
        assert!(
            !visibility.internal.contains("default_impl"),
            "trait default method must not be internal: {:?}",
            visibility.internal
        );
        assert!(
            !visibility.internal.contains("hidden_contract"),
            "private trait method must not be internal: {:?}",
            visibility.internal
        );
    }

    #[test]
    fn inherent_impl_private_methods_and_top_level_fns_stay_internal() {
        let source = r#"
pub struct Settings;

impl Default for Settings {
    fn default() -> Self {
        let s = "{"; // {
        let _ = s;
        Self
    }
}

impl Settings {
    pub fn public_api(&self) {}
    fn private_helper(&self) {}
}

fn secret_fn() {}
"#;
        let visibility = scan_visibility(source);
        assert!(visibility.exported.contains("Settings"));
        assert!(visibility.exported.contains("public_api"));
        assert!(
            !visibility.internal.contains("default"),
            "trait impl method `default` must not be internal: {:?}",
            visibility.internal
        );
        assert!(
            visibility.internal.contains("private_helper"),
            "inherent impl private method must remain internal: {:?}",
            visibility.internal
        );
        assert!(
            visibility.internal.contains("secret_fn"),
            "top-level private fn must remain internal: {:?}",
            visibility.internal
        );
    }

    #[test]
    fn grouped_and_multiline_pub_use_export_all_reexported_symbols() {
        let source = "\
mod sbom;
pub use sbom::{
    Sbom, sbom, to_cyclonedx as export_cdx,
};
pub use single::{Alpha, beta as gamma};
pub(crate) use internal_mod::{
    CrateHelper,
    raw_helper as crate_alias,
};
";
        let visibility = scan_visibility(source);
        assert!(
            visibility.exported.contains("Sbom"),
            "grouped pub use must export Sbom: {:?}",
            visibility.exported
        );
        assert!(
            visibility.exported.contains("sbom"),
            "grouped pub use must export sbom: {:?}",
            visibility.exported
        );
        assert!(
            visibility.exported.contains("export_cdx"),
            "grouped pub use must export `as` alias export_cdx: {:?}",
            visibility.exported
        );
        assert!(
            !visibility.exported.contains("to_cyclonedx"),
            "renamed original identifier must not be exported: {:?}",
            visibility.exported
        );
        assert!(
            visibility.exported.contains("Alpha"),
            "single-line grouped pub use must export Alpha: {:?}",
            visibility.exported
        );
        assert!(
            visibility.exported.contains("gamma"),
            "single-line grouped pub use must export `as` alias gamma: {:?}",
            visibility.exported
        );
        assert!(
            visibility.crate_internal.contains("CrateHelper"),
            "grouped pub(crate) use must record CrateHelper: {:?}",
            visibility.crate_internal
        );
        assert!(
            visibility.crate_internal.contains("crate_alias"),
            "grouped pub(crate) use must record alias crate_alias: {:?}",
            visibility.crate_internal
        );
        assert!(
            !visibility.internal.contains("sbom"),
            "bare `mod sbom;` must not remain in file-private internal: {:?}",
            visibility.internal
        );
    }

    #[test]
    fn bare_mod_declaration_is_crate_internal_not_file_private() {
        let source =
            "mod editor;\npub mod api;\npub(crate) mod internal_mod;\nfn file_secret() {}\n";
        let visibility = scan_visibility(source);
        assert!(
            visibility.crate_internal.contains("editor"),
            "bare `mod editor;` must be crate_internal: {:?}",
            visibility.crate_internal
        );
        assert!(
            !visibility.internal.contains("editor"),
            "bare `mod editor;` must not be file-private internal: {:?}",
            visibility.internal
        );
        assert!(visibility.exported.contains("api"));
        assert!(visibility.crate_internal.contains("internal_mod"));
        assert!(visibility.internal.contains("file_secret"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = "\
use crate::billing::invoice::total;
use super::x::{a::deep, b};
pub mod api;
mod storage;
pub use crate::reexport::item;
";

    fn extract(content: &str) -> Extraction {
        RustExtractor.extract("src/app/lib.rs", content)
    }

    #[test]
    fn rust_never_reports_declarations() {
        let extraction = extract(FIXTURE);
        assert!(extraction.declarations.is_empty());
    }

    #[test]
    fn rust_extraction_is_empty_because_the_engine_resolves_rust_itself() {
        assert_eq!(extract(FIXTURE), Extraction::default());
    }

    #[test]
    fn extractor_reports_the_rust_language() {
        assert_eq!(RustExtractor.lang(), Lang::Rust);
    }
}
