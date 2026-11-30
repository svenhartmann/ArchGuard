//! Display helpers shared by the CLI and the desktop app.

use std::borrow::Cow;

/// Repository strings must not forge a line or reorder text in a text view.
pub fn one_line(text: &str) -> Cow<'_, str> {
    Cow::Borrowed(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_is_borrowed_and_unchanged() {
        for s in ["", "src/main.rs", "Größe\tTab 🚀", r"C:\dir\file", "日本語"] {
            assert!(matches!(one_line(s), Cow::Borrowed(b) if b == s), "{s}");
        }
    }

    #[test]
    fn line_breaks_and_control_characters_become_visible() {
        assert_eq!(one_line("a\nb\rc"), "a\\u{a}b\\u{d}c");
        assert_eq!(one_line("x\u{1b}[2J"), "x\\u{1b}[2J");
        assert_eq!(
            one_line("a\u{0}b\u{7f}c\u{85}d"),
            "a\\u{0}b\\u{7f}c\\u{85}d"
        );
    }

    #[test]
    fn bidi_controls_become_visible() {
        for c in [
            '\u{61c}', '\u{200e}', '\u{200f}', '\u{202a}', '\u{202e}', '\u{2066}', '\u{2069}',
        ] {
            let out = one_line(&format!("a{c}b"));
            assert_eq!(out, format!("a\\u{{{:x}}}b", c as u32));
        }
    }

    #[test]
    fn backslash_is_not_escaped() {
        assert_eq!(one_line(r"a\nb"), r"a\nb");
    }
}
