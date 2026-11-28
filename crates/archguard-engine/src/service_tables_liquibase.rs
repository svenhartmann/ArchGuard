//! Table reader for Liquibase changelogs (YAML, JSON, XML); ticket 10 fills it.
use super::access_mapper;
use super::sql_ddl::{Mention, Note};
use std::path::Path;

/// Reads the tables one file names (ticket 10); does nothing yet.
pub(super) fn read(
    _file: &str,
    _text: &str,
    _found: &mut Vec<Mention>,
    _notes: &mut Vec<(String, Note)>,
) {
}

/// A configuration file as `read_repo_file` reads it; the head decides, not the whole file.
/// Ticket 10 decides for yaml/yml/json (root `databaseChangeLog`); until then they are not for
/// this reader (empty, nothing read) and every other extension goes the mapper way unchanged.
pub(super) fn read_source(
    root: &Path,
    rel: &str,
    ext: &str,
    limit: u64,
) -> std::io::Result<Vec<u8>> {
    match ext {
        "yaml" | "yml" | "json" => Ok(Vec::new()),
        _ => access_mapper::read_source(root, rel, ext, limit),
    }
}
