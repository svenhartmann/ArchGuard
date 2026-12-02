//! Leaky encapsulation (R17).
//!
//! A file references a symbol from another file that does not export it
//! (the symbol is only in the target's internal set). The visibility
//! input is produced by the language scanners in `archguard-extract`.
//!
//! Evidence-based rule: a reference exists when the import site (`Ref::raw`)
//! mentions the symbol as a whole identifier. Files without visibility data
//! make no claim at all — silence means "not measured", never "clean".

use std::collections::{BTreeMap, HashMap, HashSet};

use archguard_core::{Graph, Leak, Visibility};

/// References that reach past a file's exported surface.
///
/// Deterministic: results sorted by `(from_file, in_file, symbol)`,
/// evidence sorted and deduplicated. Self-references (a file reaching
/// into its own internals) are not leaks.
pub fn leaky_encapsulation(graph: &Graph, visibility: &[Visibility]) -> Vec<Leak> {
    let private_by_file = build_private_index(visibility);
    if private_by_file.is_empty() {
        return Vec::new();
    }
    let mut leaks: BTreeMap<(&str, &str, &str), Vec<String>> = BTreeMap::new();
    let mut matched_in_ref: HashSet<&str> = HashSet::new();
    for edge in &graph.edges {
        let (Some(from), Some(to)) = (graph.node_name(edge.from), graph.node_name(edge.to)) else {
            continue;
        };
        let Some(private) = (from != to).then(|| private_by_file.get(to)).flatten() else {
            continue;
        };
        record_edge_leaks(
            from,
            to,
            &edge.refs,
            private,
            &mut matched_in_ref,
            &mut leaks,
        );
    }
    leaks
        .into_iter()
        .map(|((from_file, in_file, symbol), mut evidence)| {
            evidence.sort();
            evidence.dedup();
            Leak {
                from_file: from_file.to_string(),
                symbol: symbol.to_string(),
                in_file: in_file.to_string(),
                evidence,
            }
        })
        .collect()
}

fn build_private_index(visibility: &[Visibility]) -> HashMap<&str, HashSet<&str>> {
    let mut by_file: HashMap<&str, HashSet<&str>> = HashMap::with_capacity(visibility.len());
    for entry in visibility {
        let private: HashSet<&str> = entry
            .internal
            .iter()
            .filter(|sym| !sym.is_empty() && !entry.exported.contains(*sym))
            .map(String::as_str)
            .collect();
        if !private.is_empty() {
            by_file.insert(entry.file.as_str(), private);
        }
    }
    by_file
}

fn record_edge_leaks<'a>(
    from: &'a str,
    to: &'a str,
    refs: &'a [archguard_core::Ref],
    private: &HashSet<&'a str>,
    matched: &mut HashSet<&'a str>,
    leaks: &mut BTreeMap<(&'a str, &'a str, &'a str), Vec<String>>,
) {
    for reference in refs {
        matched.clear();
        scan_private_identifiers(&reference.raw, private, matched);
        if matched.is_empty() {
            continue;
        }
        let site = format!("{}:{}", reference.file, reference.line);
        for &symbol in matched.iter() {
            leaks
                .entry((from, to, symbol))
                .or_default()
                .push(site.clone());
        }
    }
}

/// Tokenize `text` into whole identifiers in one linear pass and record
/// every identifier present in `private`.
fn scan_private_identifiers<'a>(
    text: &'a str,
    private: &HashSet<&'a str>,
    matched: &mut HashSet<&'a str>,
) {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if !is_ident_byte(bytes[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len() && is_ident_byte(bytes[i]) {
            i += 1;
        }
        if let Some(&sym) = private.get(&text[start..i]) {
            matched.insert(sym);
        }
    }
}

fn is_ident_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$'
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests_helpers::graph;

    fn visibility(file: &str, exported: &[&str], internal: &[&str]) -> Visibility {
        Visibility {
            file: file.to_string(),
            exported: exported.iter().map(|s| s.to_string()).collect(),
            internal: internal.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn access_to_an_internal_symbol_is_a_leak_with_evidence() {
        let mut g = graph(&["src/a.ts", "src/b.ts"], &[("src/a.ts", "src/b.ts")]);
        g.edges[0].refs.push(archguard_core::Ref {
            file: "src/a.ts".to_string(),
            line: 3,
            raw: "import { Thing, Secret } from './b';".to_string(),
        });
        let visibility = vec![visibility("src/b.ts", &["Thing"], &["Thing", "Secret"])];
        let leaks = leaky_encapsulation(&g, &visibility);
        assert_eq!(leaks.len(), 1, "only the non-exported symbol leaks");
        assert_eq!(leaks[0].from_file, "src/a.ts");
        assert_eq!(leaks[0].in_file, "src/b.ts");
        assert_eq!(leaks[0].symbol, "Secret");
        assert_eq!(leaks[0].evidence, ["src/a.ts:3"]);
    }

    #[test]
    fn exported_access_is_clean() {
        let mut g = graph(&["src/a.ts", "src/b.ts"], &[("src/a.ts", "src/b.ts")]);
        g.edges[0].refs.push(archguard_core::Ref {
            file: "src/a.ts".to_string(),
            line: 1,
            raw: "import { Thing } from './b';".to_string(),
        });
        let visibility = vec![visibility("src/b.ts", &["Thing"], &["Thing"])];
        assert!(leaky_encapsulation(&g, &visibility).is_empty());
    }

    #[test]
    fn underscore_prefixed_python_helpers_leak_when_reached() {
        let mut g = graph(&["a.py", "b.py"], &[("a.py", "b.py")]);
        g.edges[0].refs.push(archguard_core::Ref {
            file: "a.py".to_string(),
            line: 2,
            raw: "from b import _helper".to_string(),
        });
        let visibility = vec![visibility("b.py", &[], &["_helper"])];
        let leaks = leaky_encapsulation(&g, &visibility);
        assert_eq!(leaks.len(), 1);
        assert_eq!(leaks[0].symbol, "_helper");
    }

    #[test]
    fn identifier_boundaries_prevent_substring_false_positives() {
        let mut g = graph(&["a.ts", "b.ts"], &[("a.ts", "b.ts")]);
        g.edges[0].refs.push(archguard_core::Ref {
            file: "a.ts".to_string(),
            line: 1,
            raw: "import { Secrets } from './b'; // SecretVault too".to_string(),
        });
        let visibility = vec![visibility("b.ts", &[], &["Secret"])];
        assert!(
            leaky_encapsulation(&g, &visibility).is_empty(),
            "`Secrets`/`SecretVault` are not `Secret`"
        );
    }

    #[test]
    fn self_reference_and_unknown_visibility_make_no_claim() {
        // a → a touching its own internals is fine.
        let mut g = graph(&["a.ts"], &[("a.ts", "a.ts")]);
        g.edges[0].refs.push(archguard_core::Ref {
            file: "a.ts".to_string(),
            line: 1,
            raw: "const x = _internal;".to_string(),
        });
        let own = visibility("a.ts", &[], &["_internal"]);
        assert!(leaky_encapsulation(&g, std::slice::from_ref(&own)).is_empty());
        // A target without any visibility entry: not measured, not clean.
        let mut g2 = graph(&["a.ts", "b.ts"], &[("a.ts", "b.ts")]);
        g2.edges[0].refs.push(archguard_core::Ref {
            file: "a.ts".to_string(),
            line: 1,
            raw: "import { _x } from './b';".to_string(),
        });
        assert!(leaky_encapsulation(&g2, &[own]).is_empty());
    }

    #[test]
    fn signature_is_stable() {
        let f: fn(&Graph, &[Visibility]) -> Vec<Leak> = leaky_encapsulation;
        let _ = f;
    }
}
