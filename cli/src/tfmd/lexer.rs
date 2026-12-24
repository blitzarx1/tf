//! The lexer of `tf.md`: the format is line-oriented, so a token is a classified line.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `## ...` at column 0, outside a code fence.
    Heading,
    Blank,
    /// A line that starts (after spaces) with three backticks: opens or closes a code fence.
    Fence,
    DetailsOpen,
    DetailsClose,
    /// Anything else, and every line inside a code fence.
    Text,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token<'a> {
    pub kind: Kind,
    /// 0-based index of the line.
    pub line: usize,
    pub text: &'a str,
}

pub fn lex<S: AsRef<str>>(lines: &[S]) -> Vec<Token<'_>> {
    let mut in_fence = false;
    let mut out = Vec::with_capacity(lines.len());
    for (line, text) in lines.iter().enumerate() {
        let text = text.as_ref();
        let trimmed = text.trim_start();
        let kind = if trimmed.starts_with("```") {
            in_fence = !in_fence;
            Kind::Fence
        } else if in_fence {
            Kind::Text
        } else if text.starts_with("## ") {
            Kind::Heading
        } else if text.trim().is_empty() {
            Kind::Blank
        } else if trimmed.starts_with("<details") {
            Kind::DetailsOpen
        } else if trimmed.starts_with("</details>") {
            Kind::DetailsClose
        } else {
            Kind::Text
        };
        out.push(Token { kind, line, text });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heading_inside_a_fence_is_text() {
        let src = [
            "## [todo] a",
            "",
            "```",
            "## [todo] b",
            "```",
            "<details><summary>A</summary>",
            "</details>",
        ];
        let kinds: Vec<Kind> = lex(&src).iter().map(|t| t.kind).collect();
        assert_eq!(
            kinds,
            [
                Kind::Heading,
                Kind::Blank,
                Kind::Fence,
                Kind::Text,
                Kind::Fence,
                Kind::DetailsOpen,
                Kind::DetailsClose
            ]
        );
    }
}
