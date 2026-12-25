//! The wrapping of markdown text to the width of `tf.md`, shared by the commands that write it.
//!
//! Prose paragraphs and list items are wrapped at `WIDTH` columns (an item with a hanging indent
//! under its text); fenced code blocks and blank lines are kept as given. The same text always
//! gives the same lines, and wrapping the result again changes nothing.

pub const WIDTH: usize = 100;

enum Block {
    Blank,
    Code(Vec<String>),
    /// A list item: the marker with its indent (`  * `), and the words of its text.
    Item(String, String),
    Para(String),
}

/// `* `, `- ` or `12. ` after an indent: the length of the marker with its indent.
fn marker_len(line: &str) -> Option<usize> {
    let indent = line.len() - line.trim_start().len();
    let rest = &line[indent..];
    let m = if rest.starts_with("* ") || rest.starts_with("- ") {
        2
    } else {
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        if digits > 0 && rest[digits..].starts_with(". ") {
            digits + 2
        } else {
            return None;
        }
    };
    Some(indent + m)
}

fn blocks(text: &str) -> Vec<Block> {
    let mut out: Vec<Block> = vec![];
    let mut fence: Option<Vec<String>> = None;
    for raw in text.lines() {
        let line = raw.trim_end();
        if let Some(code) = fence.as_mut() {
            code.push(line.to_string());
            if line.trim_start().starts_with("```") {
                out.push(Block::Code(fence.take().unwrap()));
            }
        } else if line.trim_start().starts_with("```") {
            fence = Some(vec![line.to_string()]);
        } else if line.trim().is_empty() {
            if !matches!(out.last(), Some(Block::Blank)) {
                out.push(Block::Blank);
            }
        } else if let Some(m) = marker_len(line) {
            out.push(Block::Item(
                line[..m].to_string(),
                line[m..].trim().to_string(),
            ));
        } else {
            let words = line.trim();
            match out.last_mut() {
                // a line that continues an item or a paragraph
                Some(Block::Item(_, t) | Block::Para(t)) => {
                    t.push(' ');
                    t.push_str(words);
                }
                _ => out.push(Block::Para(words.to_string())),
            }
        }
    }
    if let Some(code) = fence {
        out.push(Block::Code(code));
    }
    out
}

/// The words of `text` in lines of at most `WIDTH` columns; the first line starts with `first`,
/// the next ones with `rest`. A word longer than a line stands alone.
pub fn wrap_words(first: &str, rest: &str, text: &str) -> Vec<String> {
    wrap_to(WIDTH, first, rest, text)
}

fn wrap_to(width: usize, first: &str, rest: &str, text: &str) -> Vec<String> {
    let mut out = vec![];
    let mut line = first.to_string();
    let mut empty = true;
    for w in text.split_whitespace() {
        if !empty && line.chars().count() + 1 + w.chars().count() > width {
            out.push(std::mem::replace(&mut line, rest.to_string()));
            empty = true;
        }
        if !empty {
            line.push(' ');
        }
        line.push_str(w);
        empty = false;
    }
    if !empty {
        out.push(line);
    }
    out
}

/// The lines of `text` in the format of `tf.md`: no blank line at the start or the end.
pub fn markdown(text: &str) -> Vec<String> {
    markdown_to(WIDTH, text)
}

/// `markdown` for a text that hangs inside a note: `width` columns are left for it.
pub fn markdown_to(width: usize, text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for b in blocks(text) {
        match b {
            Block::Blank => out.push(String::new()),
            Block::Code(lines) => out.extend(lines),
            Block::Item(marker, t) => {
                let rest = " ".repeat(marker.chars().count());
                out.extend(wrap_to(width, &marker, &rest, &t));
            }
            Block::Para(t) => out.extend(wrap_to(width, "", "", &t)),
        }
    }
    while out.first().is_some_and(String::is_empty) {
        out.remove(0);
    }
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_items_keep_their_structure() {
        let t = "Intro line\nsecond line.\n\n* one\n* two\n  continues here\n1. first\n";
        assert_eq!(
            markdown(t),
            [
                "Intro line second line.",
                "",
                "* one",
                "* two continues here",
                "1. first"
            ]
        );
    }

    #[test]
    fn a_long_item_hangs_under_its_text() {
        let t = format!("* {}", "word ".repeat(40));
        let lines = markdown(&t);
        assert!(lines.len() > 1);
        assert!(lines[0].starts_with("* word"));
        assert!(lines[1..].iter().all(|l| l.starts_with("  word")));
        assert!(lines.iter().all(|l| l.chars().count() <= WIDTH));
    }

    #[test]
    fn code_is_kept_as_given() {
        let t = "Run:\n\n```\n    a  b   c\n\n    long long long\n```\n\nDone.";
        assert_eq!(
            markdown(t),
            [
                "Run:",
                "",
                "```",
                "    a  b   c",
                "",
                "    long long long",
                "```",
                "",
                "Done."
            ]
        );
    }

    #[test]
    fn blanks_collapse_and_edges_go() {
        assert_eq!(markdown("\n\na\n\n\n\nb\n\n"), ["a", "", "b"]);
    }

    #[test]
    fn wrapping_twice_changes_nothing() {
        let t = format!(
            "{}\n\n* {}\n\n```\nx\n```",
            "text ".repeat(50),
            "item ".repeat(50)
        );
        let once = markdown(&t);
        assert_eq!(markdown(&once.join("\n")), once);
    }
}
