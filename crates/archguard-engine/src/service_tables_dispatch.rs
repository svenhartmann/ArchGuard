//! The readers of the later reader tickets (10-15, 20) by file extension. Each runs after
//! the readers `Scan::file` already has for the extension; all are stubs until their ticket.
use super::access::Accesses;
use super::sql_ddl::{Dialect, Mention, Note};
use super::{access_gophp, access_script, declared, django, gorm, liquibase, php, ruby};

pub(super) fn more(
    file: &str,
    text: &str,
    dialect: Dialect,
    found: &mut Vec<Mention>,
    accesses: &mut Accesses,
    notes: &mut Vec<(String, Note)>,
) {
    match file.rsplit('.').next().unwrap_or("") {
        "py" => {
            django::read(file, text, found, notes);
            access_script::read(file, text, dialect, accesses, notes);
        }
        "ts" | "tsx" | "js" | "jsx" | "mjs" => {
            access_script::read(file, text, dialect, accesses, notes)
        }
        "go" => {
            gorm::read(file, text, found, notes);
            access_gophp::read(file, text, dialect, accesses, notes);
        }
        "php" => {
            php::read(file, text, found, notes);
            access_gophp::read(file, text, dialect, accesses, notes);
        }
        "rb" => ruby::read(file, text, found, notes),
        "rs" | "prisma" => declared::read(file, text, found, notes),
        "yaml" | "yml" | "json" | "xml" => liquibase::read(file, text, found, notes),
        _ => {}
    }
}
