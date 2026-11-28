//! Table reader for Ruby table declarations; ticket 15 fills it.
use super::sql_ddl::{Mention, Note};

/// Reads the tables one file names (ticket 15); does nothing yet.
pub(super) fn read(
    _file: &str,
    _text: &str,
    _found: &mut Vec<Mention>,
    _notes: &mut Vec<(String, Note)>,
) {
}
