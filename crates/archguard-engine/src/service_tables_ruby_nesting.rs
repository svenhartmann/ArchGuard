//! Which `class`/`module` a Ruby statement sits in, by indentation (rubocop form), so that
//! `self.table_name =` is attributed to the model it is written in (ticket 16).
use super::super::sql_ddl::Note;

struct Frame {
    indent: usize,
    line: u32,
    model: bool,
}

pub(super) struct Nesting {
    /// Indentation of every line (index = line - 1); a tab counts as one.
    indent: Vec<usize>,
    frames: Vec<Frame>,
}

impl Nesting {
    pub(super) fn new(text: &str) -> Self {
        let indent = text
            .split('\n')
            .map(|l| l.bytes().take_while(|c| matches!(c, b' ' | b'\t')).count())
            .collect();
        Nesting {
            indent,
            frames: Vec::new(),
        }
    }

    fn indent(&self, line: u32) -> usize {
        self.indent.get(line as usize - 1).copied().unwrap_or(0)
    }

    /// The innermost open `class`/`module` is a model.
    pub(super) fn in_model(&self) -> bool {
        self.frames.last().is_some_and(|f| f.model)
    }

    /// A `class`/`module` starts on `line`. When its indentation is not deeper than an open
    /// model's, where that model ends is not known: a diagnostic, no guess.
    pub(super) fn open(
        &mut self,
        file: &str,
        line: u32,
        model: bool,
        notes: &mut Vec<(String, Note)>,
    ) {
        let indent = self.indent(line);
        while let Some(f) = self.frames.pop_if(|f| f.indent >= indent) {
            if f.model {
                let message = format!(
                    "Ruby class or module on line {line} is not indented deeper than the model on line {}; where the model ends is not guessed, so its table_name is not read.",
                    f.line
                );
                notes.push((file.to_owned(), Note { message, gap: true }));
            }
        }
        self.frames.push(Frame {
            indent,
            line,
            model,
        });
    }

    /// An `end` on `line` after a token on line `before`. It closes the innermost frame when it
    /// starts its line at the frame's indentation or stands on the frame's opening line.
    pub(super) fn end(&mut self, line: u32, before: Option<u32>) {
        let first = before.is_none_or(|b| b < line);
        let at = self.indent(line);
        let closes = self
            .frames
            .last()
            .is_some_and(|f| f.line == line || (first && f.indent == at));
        if closes {
            self.frames.pop();
        }
    }
}
