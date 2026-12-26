//! MarkdownCleaner — lightweight markdown to readable plain text cleaner.
//! Ported from C# AppWatch.Core.Domain.MarkdownCleaner.

/// Clean markdown into readable plain text.
/// Strips headers, links, images, code markers, HTML tags, and collapses whitespace.
/// Decodes HTML entities.
pub fn to_readable_text(markdown: Option<&str>) -> String {
    let Some(markdown) = markdown else {
        return String::new();
    };
    if markdown.trim().is_empty() {
        return String::new();
    }

    let mut text = markdown.replace("\r\n", "\n");

    // Images first (they'd otherwise leave the alt label behind)
    text = replace_regex(&text, r"!\[[^\]]*\]\([^)]*\)", "");

    // Links → keep the label
    text = replace_regex(&text, r"\[([^\]]+)\]\([^)]*\)", "$1");

    // Headers
    text = replace_regex_multiline(&text, r"^#{1,6}\s*", "");

    // Strikethrough ~~text~~
    text = replace_regex(&text, r"~~([^~\n]+)~~", "$1");

    // Bold/italic
    text = replace_regex(&text, r"\*\*?([^*\n]+)\*\*?", "$1");

    // Inline code
    text = replace_regex(&text, r"`([^`]*)`", "$1");

    // HTML tags
    text = replace_regex(&text, r"<[^>]+>", "");

    // HTML entities
    text = html_decode(&text);

    // Collapse 3+ blank lines
    text = replace_regex(&text, r"\n{3,}", "\n\n");

    text.trim().to_string()
}

fn replace_regex(input: &str, pattern: &str, replacement: &str) -> String {
    // Simple regex replacement without external crate dependency for common patterns
    // For production, use the `regex` crate
    replace_simple(input, pattern, replacement)
}

fn replace_regex_multiline(input: &str, pattern: &str, replacement: &str) -> String {
    replace_simple_multiline(input, pattern, replacement)
}

/// Simplified regex replacement for the patterns we need.
/// This is a minimal implementation — in production use the `regex` crate.
fn replace_simple(input: &str, pattern: &str, _replacement: &str) -> String {
    // For MVP, handle common patterns manually
    // In production, replace with `regex` crate
    match pattern {
        r"!\[[^\]]*\]\([^)]*\)" => remove_images(input),
        r"\[([^\]]+)\]\([^)]*\)" => replace_links(input),
        r"~~([^~\n]+)~~" => remove_strikethrough(input),
        r"\*\*?([^*\n]+)\*\*?" => remove_bold_italic(input),
        r"`([^`]*)`" => remove_inline_code(input),
        r"<[^>]+>" => remove_html_tags(input),
        r"\n{3,}" => collapse_blank_lines(input),
        _ => input.to_string(),
    }
}

fn replace_simple_multiline(input: &str, pattern: &str, _replacement: &str) -> String {
    match pattern {
        r"^#{1,6}\s*" => remove_headers(input),
        _ => input.to_string(),
    }
}

fn remove_images(input: &str) -> String {
    // Remove ![alt](url)
    let mut result = String::new();
    let mut i = 0;
    let chars: Vec<char> = input.chars().collect();
    while i < chars.len() {
        if chars[i] == '!' && i + 1 < chars.len() && chars[i + 1] == '[' {
            // Find closing ]
            if let Some(end) = chars[i + 2..].iter().position(|&c| c == ']') {
                let bracket_end = i + 2 + end;
                if bracket_end + 1 < chars.len() && chars[bracket_end + 1] == '(' {
                    // Find closing )
                    if let Some(paren_end) = chars[bracket_end + 2..].iter().position(|&c| c == ')')
                    {
                        i = bracket_end + 2 + paren_end + 1;
                        continue;
                    }
                }
            }
        }
        result.push(chars[i]);
        i += 1;
    }
    result
}

fn replace_links(input: &str) -> String {
    // Replace [label](url) with label
    let mut result = String::new();
    let mut i = 0;
    let chars: Vec<char> = input.chars().collect();
    while i < chars.len() {
        if chars[i] == '['
            && let Some(end) = chars[i + 1..].iter().position(|&c| c == ']')
        {
            let bracket_end = i + 1 + end;
            if bracket_end + 1 < chars.len()
                && chars[bracket_end + 1] == '('
                && let Some(paren_end) = chars[bracket_end + 2..].iter().position(|&c| c == ')')
            {
                let label: String = chars[i + 1..bracket_end].iter().collect();
                result.push_str(&label);
                i = bracket_end + 2 + paren_end + 1;
                continue;
            }
        }
        result.push(chars[i]);
        i += 1;
    }
    result
}

fn remove_strikethrough(input: &str) -> String {
    input.replace("~~", "")
}

fn remove_bold_italic(input: &str) -> String {
    // Remove ** and * markers
    input.replace("**", "").replace("*", "")
}

fn remove_inline_code(input: &str) -> String {
    // Remove backticks, keep content
    input.replace("`", "")
}

fn remove_html_tags(input: &str) -> String {
    let mut result = String::new();
    let mut in_tag = false;
    for c in input.chars() {
        if c == '<' {
            in_tag = true;
        } else if c == '>' {
            in_tag = false;
        } else if !in_tag {
            result.push(c);
        }
    }
    result
}

fn remove_headers(input: &str) -> String {
    let mut result = String::new();
    for line in input.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') {
            // Count # characters
            let hash_count = trimmed.chars().take_while(|&c| c == '#').count();
            if (1..=6).contains(&hash_count) {
                let content = trimmed[hash_count..].trim_start();
                result.push_str(content);
                result.push('\n');
                continue;
            }
        }
        result.push_str(line);
        result.push('\n');
    }
    result
}

fn collapse_blank_lines(input: &str) -> String {
    let mut result = String::new();
    let mut blank_count = 0;
    for line in input.lines() {
        if line.trim().is_empty() {
            blank_count += 1;
            if blank_count <= 1 {
                result.push('\n');
            }
        } else {
            blank_count = 0;
            result.push_str(line);
            result.push('\n');
        }
    }
    result
}

fn html_decode(input: &str) -> String {
    input
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_markdown_returns_empty() {
        assert_eq!(to_readable_text(None), "");
        assert_eq!(to_readable_text(Some("")), "");
        assert_eq!(to_readable_text(Some("   ")), "");
    }

    #[test]
    fn headers_are_stripped() {
        let result = to_readable_text(Some("# Title\n## Subtitle\nContent"));
        assert!(!result.contains("# Title"));
        assert!(!result.contains("## Subtitle"));
        assert!(result.contains("Title"));
        assert!(result.contains("Subtitle"));
        assert!(result.contains("Content"));
    }

    #[test]
    fn links_keep_label() {
        let result = to_readable_text(Some("[GitHub](https://github.com)"));
        assert_eq!(result, "GitHub");
    }

    #[test]
    fn images_removed() {
        let result = to_readable_text(Some("![alt](image.png)"));
        assert!(!result.contains("alt"));
        assert!(!result.contains("image.png"));
    }

    #[test]
    fn bold_italic_removed() {
        let result = to_readable_text(Some("**bold** and *italic*"));
        assert_eq!(result, "bold and italic");
    }

    #[test]
    fn html_tags_removed() {
        let result = to_readable_text(Some("<b>hello</b>"));
        assert_eq!(result, "hello");
    }

    #[test]
    fn html_entities_decoded() {
        let result = to_readable_text(Some("&amp; &lt; &gt;"));
        assert_eq!(result, "& < >");
    }

    #[test]
    fn blank_lines_collapsed() {
        let result = to_readable_text(Some("line1\n\n\n\nline2"));
        assert!(!result.contains("\n\n\n"));
    }

    #[test]
    fn strikethrough_removed() {
        let result = to_readable_text(Some("~~strikethrough~~"));
        assert_eq!(result, "strikethrough");
    }

    #[test]
    fn inline_code_removed() {
        let result = to_readable_text(Some("`code`"));
        assert_eq!(result, "code");
    }

    #[test]
    fn complex_markdown_cleaned() {
        let markdown = r"# Header
## Subheader

This is **bold** and *italic* text with a [link](https://example.com).

- List item 1
- List item 2

```rust
fn main() {}
```

<details>Hidden content</details>";
        let result = to_readable_text(Some(markdown));
        assert!(!result.contains("#"));
        assert!(!result.contains("**"));
        assert!(!result.contains("*"));
        assert!(!result.contains("<details>"));
        assert!(result.contains("Header"));
        assert!(result.contains("bold"));
        assert!(result.contains("italic"));
        assert!(result.contains("link"));
    }

    #[test]
    fn html_entities_all_decoded() {
        let result = to_readable_text(Some("&amp; &lt; &gt; &quot; &#39; &nbsp;"));
        assert!(result.contains("&"));
        assert!(result.contains("<"));
        assert!(result.contains(">"));
        assert!(result.contains("\""));
        assert!(result.contains("'"));
    }
}
