//! The MCP server handle every tool module implements methods on.

use std::path::PathBuf;

use rmcp::ErrorData;

use crate::profile::McpProfile;

/// Default page size for [`cycles_list`] (Kap. 10.1: „limit (Default 20)").
pub const DEFAULT_LIMIT: usize = 20;
/// The MCP tool handler bound to one project root and tool-surface profile.
#[derive(Debug, Clone)]
pub struct ArchguardTools {
    pub(crate) root: PathBuf,
    pub(crate) profile: McpProfile,
}
impl ArchguardTools {
    /// Bind the tools to `root` using the backward-compatible [`McpProfile::Full`]
    /// surface (the project analysed when a tool does not override the path).
    pub fn new(root: PathBuf) -> Self {
        Self::with_profile(root, McpProfile::Full)
    }

    /// Bind the tools to `root` with an explicit [`McpProfile`].
    pub fn with_profile(root: PathBuf, profile: McpProfile) -> Self {
        Self { root, profile }
    }

    /// The active MCP tool-surface profile.
    pub fn profile(&self) -> McpProfile {
        self.profile
    }
}

pub(crate) fn insight_error(error: impl std::fmt::Display) -> ErrorData {
    ErrorData::invalid_params(error.to_string(), None)
}

/// Map the optional `level` string to an engine [`archguard_engine::Level`].
pub(crate) fn parse_level(level: Option<&str>) -> Result<archguard_engine::Level, ErrorData> {
    match level.unwrap_or("module") {
        "module" => Ok(archguard_engine::Level::Module),
        "file" => Ok(archguard_engine::Level::File),
        other => Err(ErrorData::invalid_params(
            format!("unknown level {other:?}: expected \"module\" or \"file\""),
            None,
        )),
    }
}
