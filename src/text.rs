//! Escaping for user-supplied text in formatted messages.

/// Values for `parse_mode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseMode {
    Html,
    MarkdownV2,
}
impl From<ParseMode> for String {
    fn from(mode: ParseMode) -> Self {
        match mode {
            ParseMode::Html => "HTML",
            ParseMode::MarkdownV2 => "MarkdownV2",
        }
        .into()
    }
}

/// Escape text and attribute values for `ParseMode::Html`.
pub fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

fn backslash(text: &str, special: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if special.contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Escape ordinary text for `ParseMode::MarkdownV2`.
pub fn escape_markdown(text: &str) -> String {
    backslash(text, r"\_*[]()~`>#+-=|{}.!")
}
/// Escape the contents of `pre` and `code` entities in MarkdownV2.
pub fn escape_markdown_code(text: &str) -> String {
    backslash(text, r"\`")
}
/// Escape the URL inside the parentheses of a MarkdownV2 link.
pub fn escape_markdown_url(url: &str) -> String {
    backslash(url, r"\)")
}

#[cfg(test)]
#[test]
fn escapes() {
    assert_eq!(
        escape_html(r#"<a href="x">Q&A</a>"#),
        "&lt;a href=&quot;x&quot;&gt;Q&amp;A&lt;/a&gt;"
    );
    assert_eq!(escape_markdown(r"1.5 * (я) \"), r"1\.5 \* \(я\) \\");
    assert_eq!(escape_markdown_code(r"a`\*"), r"a\`\\*");
    assert_eq!(escape_markdown_url("http://x/(a)"), r"http://x/(a\)");
    assert_eq!(String::from(ParseMode::Html), "HTML");
}
