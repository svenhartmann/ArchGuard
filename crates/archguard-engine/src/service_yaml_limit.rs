//! One count limit for YAML read by libyaml, shared by the Liquibase and the deployment readers.

/// libyaml reads nested flow collections in quadratic time (32 000 levels 3.7 s, 100 000 levels
/// 14 s) and nothing short of its own lexer tells real nesting from quoted text: a YAML file
/// with more `[`/`{` bytes than this, wherever they stand, is not read.
pub(super) const FLOW_BYTES: usize = 10_000;

/// True when `text` has more `[`/`{` bytes than `FLOW_BYTES`.
pub(super) fn too_many_flow_bytes(text: &str) -> bool {
    text.bytes().filter(|b| matches!(b, b'[' | b'{')).count() > FLOW_BYTES
}
