//! The MCP server handle every tool module implements methods on.

use std::collections::BTreeMap;
use std::path::PathBuf;

use rmcp::ErrorData;
use serde_json::{Value, json};

/// Default page size for [`cycles_list`] (Kap. 10.1: „limit (Default 20)").
pub const DEFAULT_LIMIT: usize = 20;
/// The MCP tool handler bound to one project root.
#[derive(Debug, Clone)]
pub struct ArchguardTools {
    pub(crate) root: PathBuf,
}
impl ArchguardTools {
    /// Bind the tools to `root` (the project analysed when a tool does not
    /// override the path itself).
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }
}

pub(crate) fn insight_error(error: impl std::fmt::Display) -> ErrorData {
    ErrorData::invalid_params(error.to_string(), None)
}

/// Attach `packs`, resolved `pack_mapping`, `pack_overrides`, and `custom_rules`
/// to an MCP `config_view` response when fitness rules or packs are configured.
pub(crate) fn attach_fitness_config(out: &mut Value, rules: &archguard_engine::core::RulesConfig) {
    if !rules.packs.is_empty() {
        out["packs"] = json!(rules.packs);
        let mut resolved = serde_json::Map::new();
        for spec in &rules.packs {
            if let Ok(pack) = archguard_engine::core::resolve_pack(spec) {
                let slots: BTreeMap<&str, Vec<String>> = pack
                    .slots
                    .iter()
                    .map(|s| {
                        (
                            s.name,
                            archguard_engine::effective_slot_globs(
                                pack,
                                s.name,
                                &rules.pack_mapping,
                            ),
                        )
                    })
                    .collect();
                resolved.insert(pack.name.to_string(), json!(slots));
            }
        }
        out["pack_mapping"] = Value::Object(resolved);
    }
    if !rules.pack_overrides.is_empty() {
        out["pack_overrides"] = json!(rules.pack_overrides);
    }
    if !rules.custom.is_empty() {
        let summaries: Vec<Value> = rules
            .custom
            .iter()
            .map(|r| {
                json!({
                    "id": r.id,
                    "kind": r.kind.map_or("unknown", |k| k.as_str()),
                    "severity": format!("{:?}", r.severity).to_ascii_lowercase(),
                    "message": r.message,
                })
            })
            .collect();
        out["custom_rules"] = Value::Array(summaries);
    }
}
