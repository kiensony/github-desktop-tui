use super::safe;
use ratatui::prelude::*;

pub(super) const GIT_KEYWORDS: &[&str] = &[
    "fn", "let", "mut", "pub", "struct", "impl", "use", "if", "else", "enum", "return", "class",
    "def", "function", "const", "import", "for", "match", "async",
];
const EXTRA_KEYWORDS: &[&str] = &[
    "readonly",
    "interface",
    "type",
    "export",
    "from",
    "var",
    "new",
    "await",
    "in",
    "while",
    "break",
    "continue",
    "case",
    "switch",
    "try",
    "catch",
    "throw",
    "private",
    "public",
    "static",
    "as",
];

const KEYWORD: Color = Color::Rgb(255, 143, 140);
const TYPE: Color = Color::Rgb(196, 167, 255);
const STRING: Color = Color::Rgb(164, 214, 255);
const NUMBER: Color = Color::Rgb(121, 196, 255);
const COMMENT: Color = Color::Rgb(157, 168, 180);

/// Highlight one source line independently of its diff sign and background.
/// Scan from the start so panning into a string or comment keeps its color.
/// Offsets count source characters before tab expansion and escaping.
pub(super) fn spans(
    source: &str,
    pan: usize,
    width: usize,
    tab_width: usize,
) -> Vec<Span<'static>> {
    let Some((start, _)) = source.char_indices().nth(pan) else {
        return Vec::new();
    };
    // Look one character past the viewport to recognize a token at its edge.
    let (end, limit) = source[start..]
        .char_indices()
        .nth(width)
        .map_or((source.len(), source.len()), |(i, c)| {
            (start + i, start + i + c.len_utf8())
        });
    let mut spans = Vec::new();
    let tab = " ".repeat(tab_width.max(2));
    // Group adjacent tokens before allocating display text, especially for
    // long lines of punctuation in a wrapped review.
    let mut emit = |start, end, fg| {
        if start < end {
            let raw: &str = &source[start..end];
            let text = if raw.contains('\t') {
                safe(&raw.replace('\t', &tab))
            } else {
                safe(raw)
            };
            spans.push(Span::styled(text, Style { fg, ..Style::new() }));
        }
    };
    let mut run = start;
    let mut foreground = None;
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut at = 0;
    while at < end {
        let rest = &source[at..limit];
        let mut chars = rest.chars();
        let Some(first) = chars.next() else { break };
        let (len, color) = if rest.starts_with("//") || rest.starts_with("# ") {
            (rest.len(), Some(COMMENT))
        } else if let Some(body) = rest.strip_prefix("/*") {
            (body.find("*/").map_or(rest.len(), |i| i + 4), Some(COMMENT))
        } else if first == '\'' && source[..at].ends_with(['&', '<']) {
            // Rust lifetimes such as <'a> and &'a str don't open a string.
            (1, None)
        } else if matches!(first, '"' | '\'' | '`') {
            while let Some(c) = chars.next() {
                if c == '\\' {
                    chars.next();
                } else if c == first {
                    break;
                }
            }
            (rest.len() - chars.as_str().len(), Some(STRING))
        } else if word(first) {
            let len = rest.find(|c| !word(c)).unwrap_or(rest.len());
            let (token, after) = rest.split_at(len);
            let color = if GIT_KEYWORDS.contains(&token) || EXTRA_KEYWORDS.contains(&token) {
                Some(KEYWORD)
            } else if first.is_ascii_digit() || matches!(token, "true" | "false" | "null") {
                Some(NUMBER)
            } else if first.is_uppercase()
                || after.starts_with(['(', ':'])
                || matches!(
                    token,
                    "void" | "string" | "number" | "boolean" | "bool" | "int"
                )
            {
                Some(TYPE)
            } else {
                None
            };
            (len, color)
        } else {
            (first.len_utf8(), None)
        };
        if at >= start && color != foreground {
            emit(run, at, foreground);
            run = at;
        }
        foreground = color;
        at += len;
    }
    emit(run, end, foreground);
    spans
}

#[cfg(test)]
mod tests {
    use crate::ui::{PatchView, numbered, patch_lines};
    use ratatui::prelude::*;

    #[test]
    fn color_highlights_types_keywords_strings_and_comments_on_every_background() {
        let source = r#"readonly onFocus?: (row: Row) => "a\"//"; // fn"#;
        let rows = numbered(&format!("@@ -1,2 +1,2 @@\n {source}\n-{source}\n+{source}"));
        let patch = PatchView {
            rows: &rows[1..],
            color: true,
            ..Default::default()
        };
        let (lines, _) = patch_lines(patch, false, 80, 3);
        let mut cells = Buffer::empty(Rect::new(0, 0, 80, 3));
        for (y, line) in lines.iter().enumerate() {
            assert!(line.to_string().contains(source));
            cells.set_line(0, y as u16, line, 80);
        }
        let fg = |needle: &str| {
            let x = 13 + source.find(needle).unwrap() as u16;
            let color = cells[(x, 0)].fg;
            assert_eq!(cells[(x, 1)].fg, color);
            assert_eq!(cells[(x, 2)].fg, color);
            color
        };
        let colors = [
            fg("readonly"),
            fg("onFocus"),
            fg("Row"),
            fg("\"a"),
            fg("// fn"),
        ];
        for (index, color) in colors.iter().enumerate() {
            assert!(!colors[..index].contains(color));
        }
        assert_eq!(fg("//\""), fg("\"a"));
        assert_eq!(fg("fn"), fg("// fn"));
        assert_eq!(fg("?"), fg("onFocus"));
    }

    #[test]
    fn panning_inside_a_comment_keeps_its_color_and_escapes_controls() {
        let rows = numbered("@@ -0,0 +1 @@\n+/** λ字: fn\tmain\x1b */ const n = 42;");
        let draw = |horizontal| {
            let patch = PatchView {
                rows: &rows[1..],
                horizontal,
                tab_width: 4,
                color: true,
                ..Default::default()
            };
            let (lines, _) = patch_lines(patch, false, 24, 1);
            let mut buf = Buffer::empty(Rect::new(0, 0, 24, 1));
            buf.set_line(0, 0, &lines[0], 24);
            (lines[0].to_string(), buf)
        };
        let first = draw(0).1;
        let (text, panned) = draw(8);
        assert!(text.starts_with("+fn    main\\u{1b} */ const"));
        assert_eq!(panned[(1, 0)].fg, first[(1, 0)].fg);
        assert_ne!(panned[(21, 0)].fg, panned[(1, 0)].fg);
        assert_eq!(draw(usize::MAX).0.trim(), "+");
    }

    #[test]
    fn syntax_preserves_the_escaped_source_at_every_scroll_position() {
        let source = "fn café(字: T) { \"/*λ*/\" }\t// \x1b[31m\u{202e}";
        for pan in 0..=source.chars().count() + 1 {
            for width in [0, 1, 2, 8, 29, 80] {
                let actual = Line::from(super::spans(source, pan, width, 4));
                let visible = source.chars().skip(pan).take(width).collect::<String>();
                let expected = super::safe(&visible.replace('\t', "    "));
                assert_eq!(actual.to_string(), expected, "pan {pan}, width {width}");
            }
        }
    }

    #[test]
    fn long_runs_of_punctuation_share_a_span_and_preserve_the_original_text() {
        let source = format!(
            "{} fn take<'a>(v: &'a str) -> i32 {{ 42 }}",
            "{} ".repeat(5000)
        );
        let spans = super::spans(&source, 0, source.len(), 2);
        assert!(spans.len() < 20, "{} spans", spans.len());
        assert!(
            spans
                .iter()
                .any(|s| s.content == "42" && s.style.fg == Some(super::NUMBER))
        );
        assert!(!spans.iter().any(|s| s.style.fg == Some(super::STRING)));
        assert_eq!(Line::from(spans).to_string(), source);
    }
}
