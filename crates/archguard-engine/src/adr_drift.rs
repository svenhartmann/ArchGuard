//! Safe ADR Markdown scanner and deterministic TOML/Markdown merger (F3).
//!
//! Scans `[architecture] adr_dir` without following symlinks or escaping `root`
//! (via `archguard_flow_common::project_files::read_repo_file`), parses ADR
//! metadata in a single linear pass with no backtracking regexes, merges with
//! `config.architecture.decisions`, and delegates enforcement evaluation to
//! [`archguard_analysis::evaluate_adr_drift`].

use std::collections::{BTreeMap, BTreeSet};
use std::iter::Peekable;
use std::path::{Component, Path, PathBuf};
use std::str::Lines;

use archguard_core::{AdrDriftReport, ArchitectureDecision, Config, Finding, Graph};
use archguard_flow_common::project_files::read_repo_file;

/// Maximum byte size accepted per ADR Markdown file (256 KiB).
const MAX_ADR_FILE_BYTES: u64 = 256 * 1024;
/// Maximum number of ADR Markdown files scanned per project.
const MAX_ADR_FILES: usize = 500;
/// Upper bound on raw directory entries inspected while selecting candidates.
const MAX_DIR_ENTRIES: usize = 10_000;

/// Scan configured Markdown ADRs, deterministically merge with
/// `config.architecture.decisions`, and evaluate drift against `config`, `graph`,
/// and `findings`.
#[tracing::instrument(skip_all)]
pub fn analyze_adr_drift(
    root: &Path,
    config: &Config,
    graph: &Graph,
    findings: &[Finding],
) -> AdrDriftReport {
    let scanned = scan_adr_dir(root, config.architecture.adr_dir.as_deref());
    let merged = merge_decisions(scanned, &config.architecture.decisions);
    archguard_analysis::evaluate_adr_drift(&merged, config, graph, findings)
}

fn scan_adr_dir(root: &Path, adr_dir: Option<&str>) -> Vec<ArchitectureDecision> {
    let Some(rel_dir) = adr_dir.and_then(sanitize_rel_dir) else {
        return Vec::new();
    };
    let Some(full_dir) = verify_non_symlink_dir(root, &rel_dir) else {
        return Vec::new();
    };
    let mut decisions = Vec::new();
    for file_name in collect_candidate_md_files(&full_dir) {
        let rel_file = rel_dir.join(&file_name);
        let Ok(bytes) = read_repo_file(root, &rel_file, MAX_ADR_FILE_BYTES) else {
            continue;
        };
        let Ok(text) = String::from_utf8(bytes) else {
            continue;
        };
        if let Some(decision) = parse_adr_markdown(&text) {
            decisions.push(decision);
        }
    }
    decisions
}

fn sanitize_rel_dir(raw: &str) -> Option<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains('\0') {
        return None;
    }
    let mut normalized = PathBuf::new();
    for component in Path::new(trimmed).components() {
        match component {
            Component::Normal(seg) => normalized.push(seg),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    (!normalized.as_os_str().is_empty()).then_some(normalized)
}

fn verify_non_symlink_dir(root: &Path, rel_dir: &Path) -> Option<PathBuf> {
    if !std::fs::metadata(root).ok()?.is_dir() {
        return None;
    }
    let mut current = root.to_path_buf();
    for component in rel_dir.components() {
        current.push(component);
        let meta = std::fs::symlink_metadata(&current).ok()?;
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return None;
        }
    }
    Some(current)
}

fn collect_candidate_md_files(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut selected: BTreeSet<String> = BTreeSet::new();
    for entry in entries.take(MAX_DIR_ENTRIES).flatten() {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if !ft.is_file() {
            continue;
        }
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if !Path::new(&name)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
        {
            continue;
        }
        if selected.len() < MAX_ADR_FILES {
            selected.insert(name);
        } else if selected.last().is_some_and(|last| name < *last) {
            selected.pop_last();
            selected.insert(name);
        }
    }
    selected.into_iter().collect()
}

fn merge_decisions(
    scanned: Vec<ArchitectureDecision>,
    configured: &[ArchitectureDecision],
) -> Vec<ArchitectureDecision> {
    let mut by_key: BTreeMap<String, ArchitectureDecision> = BTreeMap::new();
    for mut decision in scanned {
        let raw_guards = std::mem::take(&mut decision.guards);
        extend_unique(&mut decision.guards, &raw_guards);
        let key = canonical_adr_key(&decision.id);
        match by_key.get_mut(&key) {
            Some(existing) => extend_unique(&mut existing.guards, &decision.guards),
            None => {
                by_key.insert(key, decision);
            }
        }
    }
    for decision in configured {
        let key = canonical_adr_key(&decision.id);
        match by_key.get_mut(&key) {
            Some(existing) => apply_toml_override(existing, decision),
            None => {
                let mut cloned = decision.clone();
                let raw_guards = std::mem::take(&mut cloned.guards);
                extend_unique(&mut cloned.guards, &raw_guards);
                by_key.insert(key, cloned);
            }
        }
    }
    let mut merged: Vec<ArchitectureDecision> = by_key.into_values().collect();
    merged.sort_by(|a, b| a.id.cmp(&b.id));
    merged
}

fn apply_toml_override(target: &mut ArchitectureDecision, configured: &ArchitectureDecision) {
    if !configured.title.trim().is_empty() {
        target.title = configured.title.clone();
    }
    if !configured.status.trim().is_empty() {
        target.status = configured.status.clone();
    }
    if !configured.chosen_option.trim().is_empty() {
        target.chosen_option = configured.chosen_option.clone();
    }
    if !configured.alternatives.is_empty() {
        target.alternatives = configured.alternatives.clone();
    }
    if !configured.trade_offs.is_empty() {
        target.trade_offs = configured.trade_offs.clone();
    }
    extend_unique(&mut target.links, &configured.links);
    extend_unique(&mut target.guards, &configured.guards);
}

fn extend_unique(target: &mut Vec<String>, items: &[String]) {
    let mut seen: BTreeSet<String> = target.iter().cloned().collect();
    for item in items {
        let trimmed = item.trim();
        if !trimmed.is_empty() && seen.insert(trimmed.to_string()) {
            target.push(trimmed.to_string());
        }
    }
}

fn canonical_adr_key(id: &str) -> String {
    let trimmed = id.trim();
    let digits = if let Some(rest) = strip_adr_prefix(trimmed) {
        Some(rest)
    } else if !trimmed.is_empty() && trimmed.bytes().all(|b| b.is_ascii_digit()) {
        Some(trimmed)
    } else {
        None
    };
    if let Some(raw_digits) = digits
        && !raw_digits.is_empty()
        && raw_digits.bytes().all(|b| b.is_ascii_digit())
    {
        let stripped = raw_digits.trim_start_matches('0');
        let num = if stripped.is_empty() { "0" } else { stripped };
        return format!("ADR#{num}");
    }
    trimmed.to_ascii_uppercase()
}

fn strip_adr_prefix(s: &str) -> Option<&str> {
    let head = s.get(..3)?;
    if !head.eq_ignore_ascii_case("ADR") {
        return None;
    }
    let rest = &s[3..];
    let after_sep = rest
        .strip_prefix('-')
        .or_else(|| rest.strip_prefix(' '))?
        .trim_start_matches([' ', '-']);
    Some(after_sep)
}

fn parse_adr_markdown(text: &str) -> Option<ArchitectureDecision> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines = text.lines().peekable();
    let mut guards = if lines.peek().is_some_and(|l| l.trim_end() == "---") {
        parse_frontmatter(&mut lines)?
    } else {
        Vec::new()
    };

    let mut heading: Option<(String, String)> = None;
    let mut status: Option<String> = None;
    let mut fence: Option<(char, usize)> = None;

    for line in lines {
        if let Some((fc, flen)) = fence {
            if fence_closes(line, fc, flen) {
                fence = None;
            }
            continue;
        }
        if let Some(opened) = fence_marker(line) {
            fence = Some(opened);
            continue;
        }
        if heading.is_none()
            && let Some(parsed) = parse_adr_heading(line)
        {
            heading = Some(parsed);
            continue;
        }
        if let Some((label, value)) = parse_bullet_field(line) {
            if label.eq_ignore_ascii_case("status") && status.is_none() && !value.is_empty() {
                status = Some(value.to_string());
            } else if label.eq_ignore_ascii_case("guards") {
                parse_inline_guards(value, &mut guards);
            }
        }
    }

    let (id, title) = heading?;
    let mut deduped = Vec::with_capacity(guards.len());
    extend_unique(&mut deduped, &guards);
    Some(ArchitectureDecision {
        id,
        title,
        status: status.unwrap_or_default(),
        guards: deduped,
        ..Default::default()
    })
}

fn parse_frontmatter(lines: &mut Peekable<Lines<'_>>) -> Option<Vec<String>> {
    let _opening = lines.next()?;
    let mut guards = Vec::new();
    let mut in_guards_list = false;
    for line in lines {
        let end_trimmed = line.trim_end();
        if end_trimmed == "---" || end_trimmed == "..." {
            return Some(guards);
        }
        if !line.starts_with([' ', '\t']) {
            in_guards_list = handle_frontmatter_key(line, &mut guards);
        } else if in_guards_list {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            if let Some(rest) = trimmed
                .strip_prefix('-')
                .filter(|r| r.is_empty() || r.starts_with([' ', '\t']))
            {
                let value = clean_yaml_scalar(rest.trim());
                if !value.is_empty() {
                    guards.push(value.to_string());
                }
            } else {
                in_guards_list = false;
            }
        }
    }
    None
}

fn handle_frontmatter_key(line: &str, guards: &mut Vec<String>) -> bool {
    let Some((raw_key, raw_val)) = line.split_once(':') else {
        return false;
    };
    let key = raw_key.trim();
    if key != "guards" && key != "archguard_rules" {
        return false;
    }
    let val = raw_val.trim();
    if val.is_empty() || val.starts_with('#') {
        return true;
    }
    if val.starts_with('[') && val.ends_with(']') {
        for item in val[1..val.len() - 1].split(',') {
            let cleaned = clean_yaml_scalar(item.trim());
            if !cleaned.is_empty() {
                guards.push(cleaned.to_string());
            }
        }
    }
    false
}

fn clean_yaml_scalar(raw: &str) -> &str {
    let bytes = raw.as_bytes();
    if bytes.len() >= 2
        && ((bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"')
            || (bytes[0] == b'\'' && bytes[bytes.len() - 1] == b'\'')
            || (bytes[0] == b'`' && bytes[bytes.len() - 1] == b'`'))
    {
        return raw[1..raw.len() - 1].trim();
    }
    raw.trim()
}

fn parse_adr_heading(line: &str) -> Option<(String, String)> {
    let rest = line.strip_prefix("# ")?.trim_start();
    let after_prefix = strip_adr_prefix(rest)?;
    let digit_len = after_prefix
        .bytes()
        .take_while(|b| b.is_ascii_digit())
        .count();
    if digit_len == 0 {
        return None;
    }
    let digits = &after_prefix[..digit_len];
    let after_digits = after_prefix[digit_len..].trim_start();
    let title = after_digits.strip_prefix(':')?.trim();
    if title.is_empty() {
        return None;
    }
    Some((format!("ADR-{digits}"), title.to_string()))
}

fn parse_bullet_field(line: &str) -> Option<(&str, &str)> {
    let rest = line
        .strip_prefix("- ")
        .or_else(|| line.strip_prefix("* "))?
        .trim_start();
    let after_open = rest.strip_prefix("**")?;
    let (raw_label, after_close) = after_open.split_once("**")?;
    if let Some(label) = raw_label.strip_suffix(':') {
        return Some((label.trim(), after_close.trim()));
    }
    let after_colon = after_close.trim_start().strip_prefix(':')?;
    Some((raw_label.trim(), after_colon.trim()))
}

fn parse_inline_guards(value: &str, out: &mut Vec<String>) {
    for part in value.split(',') {
        let cleaned = part.trim().trim_matches('`').trim();
        if !cleaned.is_empty() {
            out.push(cleaned.to_string());
        }
    }
}

fn fence_marker(line: &str) -> Option<(char, usize)> {
    let spaces = line.bytes().take_while(|&b| b == b' ').count();
    if spaces > 3 {
        return None;
    }
    let rest = &line[spaces..];
    let ch = rest.chars().next()?;
    if ch != '`' && ch != '~' {
        return None;
    }
    let count = rest.bytes().take_while(|&b| b == ch as u8).count();
    if count < 3 || (ch == '`' && rest[count..].contains('`')) {
        return None;
    }
    Some((ch, count))
}

fn fence_closes(line: &str, ch: char, min_len: usize) -> bool {
    let spaces = line.bytes().take_while(|&b| b == b' ').count();
    if spaces > 3 {
        return false;
    }
    let rest = &line[spaces..];
    let count = rest.bytes().take_while(|&b| b == ch as u8).count();
    count >= min_len && rest[count..].trim().is_empty()
}
