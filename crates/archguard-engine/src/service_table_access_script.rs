//! SQL access reader for Python and TypeScript/JavaScript source; ticket 20 fills it.
use super::access::Accesses;
use super::sql_ddl::{Dialect, Note};

/// The accesses and diagnostics of one source file (ticket 20); does nothing yet.
pub(super) fn read(
    _file: &str,
    _text: &str,
    _dialect: Dialect,
    _found: &mut Accesses,
    _notes: &mut Vec<(String, Note)>,
) {
}
