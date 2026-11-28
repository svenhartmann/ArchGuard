//! Table reader for PHP table declarations; ticket 14 fills it.
use super::sql_ddl::{Mention, Note};

/// Reads the tables one file names (ticket 14); does nothing yet.
pub(super) fn read(
    _file: &str,
    _text: &str,
    _found: &mut Vec<Mention>,
    _notes: &mut Vec<(String, Note)>,
) {
}
