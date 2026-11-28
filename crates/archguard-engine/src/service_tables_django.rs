//! Table reader for Django models; ticket 12 fills it.
use super::sql_ddl::{Mention, Note};

/// Reads the tables one file names (ticket 12); does nothing yet.
pub(super) fn read(
    _file: &str,
    _text: &str,
    _found: &mut Vec<Mention>,
    _notes: &mut Vec<(String, Note)>,
) {
}
