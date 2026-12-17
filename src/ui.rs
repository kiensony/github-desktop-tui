pub fn safe(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        if c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}') {
            out.extend(c.escape_debug())
        } else {
            out.push(c)
        }
    }
    out
}
#[cfg(test)]
#[test]
fn terminal_controls_are_printable() {
    assert_eq!(safe("é\n\t\x1b]0;"), "é\\n\\t\\u{1b}]0;");
}
