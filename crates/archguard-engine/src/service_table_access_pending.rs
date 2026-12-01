//! Diagnostics that count what a limit left out, and the check whether a file holds SQL
//! literals at all.
use super::access::{Accesses, CAP, MORE, Reader, Tally};
use super::sql_ddl::Note;

impl Reader<'_> {
    /// One more case of the limit `slot`; its diagnostic is written at the first case and
    /// rewritten with the count at each later one (`template` has `{n}` and `{line}`).
    /// Without room for its own line it is counted by the cap.
    pub(super) fn count(&mut self, slot: usize, line: u32, template: &str) {
        if self.tally[slot].at.is_none() {
            if slot != CAP && self.budget <= 1 {
                return self.count(CAP, line, MORE);
            }
            if slot != CAP {
                self.budget -= 1;
            }
            let note = Note {
                message: String::new(),
                gap: true,
            };
            self.notes.push((self.file.to_owned(), note));
            self.tally[slot] = Tally {
                at: Some(self.notes.len() - 1),
                line,
                n: 0,
            };
        }
        let t = &mut self.tally[slot];
        t.n += 1;
        let message = template
            .replace("{line}", &t.line.to_string())
            .replace("{n}", &t.n.to_string());
        if let Some(at) = t.at {
            self.notes[at].1.message = message;
        }
    }
}

impl Accesses {
    /// Whether the file's SQL positions gave an access (candidates from any literal do not count).
    pub(crate) fn any(&self) -> bool {
        !self.map.is_empty()
    }
}
