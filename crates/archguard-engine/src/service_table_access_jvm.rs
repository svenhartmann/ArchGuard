//! SQL string literals in Java and Kotlin (ADR 0012).
use super::access::Accesses;
use super::sql_ddl::{Dialect, Note};

pub(super) fn read(
    _file: &str,
    _text: &str,
    _dialect: Dialect,
    _found: &mut Accesses,
    _notes: &mut Vec<(String, Note)>,
) {
}
