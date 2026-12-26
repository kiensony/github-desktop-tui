use super::{run_git, status::Change};
use std::{collections::BTreeSet, ffi::OsStr, path::Path};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Staged,
    #[default]
    Unstaged,
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    pub ignore_space: bool,
    pub full: bool,
}

pub fn patch(root: &Path, file: &Change, kind: Kind, opts: Options) -> Result<String, String> {
    const MAX: u64 = 1 << 20;
    if file.conflict {
        return Err(
            "Conflict. Resolve this path and stage it before reviewing the ordinary patch.".into(),
        );
    }
    let mut args: Vec<&OsStr> = [
        "diff",
        "--no-color",
        "--no-ext-diff",
        "--no-textconv",
        "--submodule=short",
        "--src-prefix=a/",
        "--dst-prefix=b/",
        "--find-renames",
    ]
    .map(OsStr::new)
    .into();
    if opts.ignore_space {
        args.push(OsStr::new("-w"))
    }
    if opts.full {
        args.push(OsStr::new("-U100000000"))
    }
    if kind == Kind::Staged {
        args.push(OsStr::new("--cached"))
    }
    if file.xy[1] == b'?' {
        let meta = root
            .join(&file.path)
            .symlink_metadata()
            .map_err(|_| "File unavailable. Refresh.")?;
        if !meta.is_file() && !meta.is_symlink() {
            return Err("Special file. Preview unavailable.".into());
        }
        if meta.len() > MAX {
            return Err("File too large to preview (1 MiB limit).".into());
        }
        args.extend(["--no-index", "--", "/dev/null"].map(OsStr::new));
    } else {
        args.push(OsStr::new("--"));
        if let Some(old) = &file.old
            && kind == Kind::Staged
        {
            args.push(old.as_os_str());
        }
    }
    args.push(file.path.as_os_str());
    let bytes = run_git(root, &args, None, MAX)?;
    if bytes.is_empty() {
        return Err(
            "No visible patch. Check whitespace settings, submodule state or refresh.".into(),
        );
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

#[cfg(test)]
#[test]
fn line_checks_exclude_link_targets_and_submodule_revisions() {
    for mode in ["120000", "160000"] {
        let raw = format!(
            "diff --git a/link b/link\nindex 1111111..2222222 {mode}\n--- a/link\n+++ b/link\n@@ -1 +1 @@\n-before\n+after\n"
        );
        assert!(fragment(&raw, 6, false, false).is_err());
    }
}

#[cfg(test)]
#[test]
fn selected_lines_span_hunks_and_never_include_an_unchecked_edit() {
    let raw = "diff --git a/f b/f\n--- a/f\n+++ b/f\n@@ -1,2 +1,3 @@\n-a\n+b\n+skip\n c\n@@ -9 +10 @@\n-ignore\n+other\n@@ -24 +25,2 @@\n tail\n+last\n\\ No newline at end of file\n";
    let selected = [4, 5, 13].into();
    let kept = selected_patch(raw, &selected, false).unwrap();
    assert!(kept.contains("-a\n+b\n c\n"));
    assert!(kept.ends_with(" tail\n+last\n\\ No newline at end of file\n"));
    assert!(!kept.contains("skip") && !kept.contains("ignore") && !kept.contains("other"));
    assert!(selected_patch(raw, &[1, 5].into(), false).is_err());
    assert!(selected_patch(raw, &[5, 7].into(), false).is_err());
    assert!(selected_patch(raw, &[5, 99].into(), false).is_err());
    assert!(selected_patch(raw, &BTreeSet::new(), false).is_err());
}

pub fn fragment(raw: &str, cursor: usize, hunk: bool, reverse: bool) -> Result<String, String> {
    if !hunk {
        return selected_patch(raw, &[cursor].into(), reverse);
    }
    let rows: Vec<_> = raw.lines().collect();
    let start = rows
        .get(..=cursor)
        .and_then(|r| r.iter().rposition(|row| row.starts_with("@@ ")))
        .ok_or("Move the desired hunk to the top of the patch.")?;
    let selected = rows
        .iter()
        .enumerate()
        .skip(start + 1)
        .take_while(|(_, row)| !row.starts_with("@@ "))
        .filter_map(|(i, row)| row.starts_with(['+', '-']).then_some(i))
        .collect();
    selected_patch(raw, &selected, reverse)
}

/// Check the file header without building a speculative patch on every
/// preview. The picker and the Git write path must agree on eligible files.
pub(crate) fn first_text_hunk(raw: &str, reverse: bool) -> Result<usize, &'static str> {
    if raw.contains('\u{fffd}') {
        return Err("Use whole-file actions for non-UTF-8 files.");
    }
    for (i, row) in raw.lines().enumerate() {
        if row.starts_with("@@ ") {
            return Ok(i);
        }
        if row.starts_with("rename ")
            || row.starts_with("deleted file")
            || row.starts_with("old mode")
            || (row.starts_with("new file") && (reverse || !row.starts_with("new file mode 100")))
            || (row.starts_with("index ")
                && matches!(row.split_whitespace().last(), Some("120000" | "160000")))
        {
            return Err("Use whole-file actions for this file type or mode change.");
        }
    }
    Err("Select a text hunk.")
}

/// Produce a single-file patch for git apply --recount. In reverse mode
/// omitted insertions are already in the target and must become context.
pub fn selected_patch(
    raw: &str,
    selected: &BTreeSet<usize>,
    reverse: bool,
) -> Result<String, String> {
    let first = first_text_hunk(raw, reverse)?;
    let rows: Vec<_> = raw.split_inclusive('\n').collect();
    let mut output = rows[..first].concat();
    let mut found = 0;
    let mut offset = first;
    let mut delta = 0isize;
    for hunk in rows[first..].chunk_by(|_, next| !next.starts_with("@@ ")) {
        let start = offset + 1;
        offset += hunk.len();
        if hunk.iter().any(|row| row.starts_with("diff --git ")) {
            return Err("Select lines from a single text file.".into());
        }
        if selected.range(start..offset).next().is_none() {
            continue;
        }
        let mut body = String::new();
        let mut keep = true;
        for (index, &row) in (start..).zip(&hunk[1..]) {
            if row.starts_with('\\') {
                if keep {
                    body.push_str(row);
                }
                continue;
            }
            keep = true;
            if row.starts_with(['+', '-']) {
                if selected.contains(&index) {
                    found += 1;
                } else if row.starts_with(if reverse { '+' } else { '-' }) {
                    body.push(' ');
                    body.push_str(&row[1..]);
                    continue;
                } else {
                    keep = false;
                    continue;
                }
            }
            body.push_str(row);
        }
        // --recount corrects lengths, but Git still searches at the supplied
        // output position. An omitted earlier edit can otherwise cause Git to
        // apply a hunk to a different occurrence of identical context.
        let invalid = "Invalid patch coordinates. Refresh before selecting lines.";
        let (ranges, suffix) = hunk[0]
            .strip_prefix("@@ -")
            .and_then(|s| s.split_once(" @@"))
            .ok_or(invalid)?;
        let (old, new) = ranges.split_once(" +").ok_or(invalid)?;
        let from = if reverse { new } else { old };
        let pos = from
            .split(',')
            .next()
            .and_then(|s| s.parse::<usize>().ok())
            .ok_or(invalid)?;
        let before = body.lines().filter(|s| s.starts_with([' ', '-'])).count();
        let after = body.lines().filter(|s| s.starts_with([' ', '+'])).count();
        let (input, output_len) = if reverse {
            (after, before)
        } else {
            (before, after)
        };
        // Empty ranges point just before the first affected line.
        let to = pos
            .checked_sub(usize::from(input > 0))
            .and_then(|n| n.checked_add_signed(delta))
            .and_then(|n| n.checked_add(usize::from(output_len > 0)))
            .ok_or(invalid)?;
        let (left, right) = if reverse { (to, pos) } else { (pos, to) };
        output.push_str(&format!("@@ -{left},{before} +{right},{after} @@{suffix}"));
        output.push_str(&body);
        delta += output_len as isize - input as isize;
    }
    if found == 0 || found != selected.len() {
        return Err("Select a + or - line in a text hunk.".into());
    }
    Ok(output)
}

#[cfg(test)]
#[test]
fn partial_patch_keeps_opposite_side_as_context() {
    let patch = "diff --git a/f b/f\nindex 123..456 100644\n--- a/f\n+++ b/f\n@@ -1,2 +1,2 @@\n-old\n+new\n end\n@@ -10 +10 @@\n-a\n+b\n";
    assert!(
        fragment(patch, 6, false, false)
            .unwrap()
            .ends_with(" old\n+new\n end\n")
    );
    assert!(
        fragment(patch, 5, false, true)
            .unwrap()
            .ends_with("-old\n new\n end\n")
    );
    assert!(
        fragment(patch, 9, true, false)
            .unwrap()
            .ends_with("-a\n+b\n")
    );
    assert!(fragment(patch, 2, true, false).is_err());
    assert!(fragment(patch, 99, true, false).is_err());
    assert!(fragment(patch, 7, false, false).is_err());
}
