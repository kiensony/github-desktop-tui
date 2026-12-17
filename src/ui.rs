#[derive(Debug, Clone)]
pub struct Row {
    pub text: String,
    pub numbers: (Option<usize>, Option<usize>),
}
pub fn numbered(patch: &str) -> Vec<Row> {
    let mut positions = None;
    patch
        .lines()
        .map(|line| {
            let mut numbers = (None, None);
            if line.starts_with("diff --git ") {
                positions = None
            }
            if let Some(header) = line.strip_prefix("@@ ") {
                let mut ranges = header
                    .split_whitespace()
                    .take(2)
                    .map(|s| s.get(1..)?.split(',').next()?.parse::<usize>().ok());
                positions = ranges.next().flatten().zip(ranges.next().flatten());
            } else if let Some((old, new)) = &mut positions {
                if line.starts_with([' ', '-']) {
                    numbers.0 = Some(*old);
                    *old = old.saturating_add(1)
                }
                if line.starts_with([' ', '+']) {
                    numbers.1 = Some(*new);
                    *new = new.saturating_add(1)
                }
            }
            Row {
                text: line.to_owned(),
                numbers,
            }
        })
        .collect()
}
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
#[cfg(test)]
#[test]
fn numbers_restart_at_each_hunk() {
    let rows = numbered("--- a\n+++ b\n@@ -4,2 +9,2 @@\n-old\n+new\n same\n@@ -51 +1 @@\n+x");
    assert_eq!(rows[0].numbers, (None, None));
    assert_eq!(rows[3].numbers, (Some(4), None));
    assert_eq!(rows[4].numbers, (None, Some(9)));
    assert_eq!(rows[5].numbers, (Some(5), Some(10)));
    assert_eq!(rows[7].numbers, (None, Some(1)));
}
