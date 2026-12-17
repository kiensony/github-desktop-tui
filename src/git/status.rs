use std::{ffi::OsStr, os::unix::ffi::OsStrExt, path::PathBuf};
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Branch {
    Unborn(String),
    Named(String),
    Detached(String),
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub xy: [u8; 2],
    pub path: PathBuf,
    pub old: Option<PathBuf>,
    pub conflict: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub branch: Branch,
    pub oid: Option<String>,
    pub files: Vec<Change>,
    pub tracking: String,
}
pub fn parse_status(data: &[u8]) -> Result<Status, String> {
    const BAD: &str = "Malformed Git status. Refresh or check your Git version.";
    let mut rows = data.split(|b| *b == 0);
    let mut files = vec![];
    let (mut head, mut oid) = (None, None);
    let mut tracking = String::new();
    let path = |bytes: &[u8]| {
        if bytes.is_empty() {
            Err(BAD)
        } else {
            Ok(PathBuf::from(OsStr::from_bytes(bytes)))
        }
    };
    while let Some(row) = rows.next() {
        if row.is_empty() {
            continue;
        }
        if let Some(header) = row.strip_prefix(b"# ") {
            let h = String::from_utf8_lossy(header);
            if let Some(name) = h.strip_prefix("branch.head ") {
                head = Some(name.to_string())
            }
            if let Some(id) = h.strip_prefix("branch.oid ") {
                oid = Some(id.to_string())
            }
            if let Some(info) = h.strip_prefix("branch.upstream ") {
                tracking.push_str(info)
            }
            if let Some(info) = h.strip_prefix("branch.ab ") {
                tracking.push(' ');
                tracking.push_str(info)
            }
            continue;
        }
        let fields = match row[0] {
            b'1' => 9,
            b'2' => 10,
            b'u' => 11,
            b'?' => 2,
            b'!' => continue,
            _ => return Err(BAD.into()),
        };
        let parts: Vec<_> = row.splitn(fields, |b| *b == b' ').collect();
        if parts.len() != fields {
            return Err(BAD.into());
        }
        let xy = if fields == 2 {
            *b".?"
        } else {
            parts[1].try_into().map_err(|_| BAD)?
        };
        let old = if row[0] == b'2' {
            Some(path(rows.next().ok_or(BAD)?)?)
        } else {
            None
        };
        files.push(Change {
            path: path(parts[fields - 1])?,
            xy,
            old,
            conflict: row[0] == b'u',
        });
    }
    let name = head.ok_or(BAD)?;
    let id = oid.ok_or(BAD)?;
    let branch = if name == "(detached)" {
        Branch::Detached(id.clone())
    } else if id == "(initial)" {
        Branch::Unborn(name)
    } else {
        Branch::Named(name)
    };
    Ok(Status {
        branch,
        oid: (id != "(initial)").then_some(id),
        files,
        tracking,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_columns_and_raw_paths() {
        let s=parse_status(b"# branch.oid (initial)\0# branch.head main\x001 MM N... a b c d e -a\nb\x002 R. N... a b c d e R100 new name\0old\0u UU N... a b c d e f g conflict\0? x\0").unwrap();
        assert_eq!(s.branch, Branch::Unborn("main".into()));
        assert_eq!(s.files.len(), 4);
        assert_eq!(s.files[0].xy, *b"MM");
        assert_eq!(s.files[0].path, PathBuf::from("-a\nb"));
        assert_eq!(s.files[1].old, Some("old".into()));
        assert!(s.files[2].conflict);
        assert_eq!(s.files[3].xy, *b".?");
    }
    #[test]
    fn separates_detached_and_invalid() {
        assert_eq!(
            parse_status(b"# branch.oid abc\0# branch.head (detached)\0")
                .unwrap()
                .branch,
            Branch::Detached("abc".into())
        );
        for bad in [
            b"".as_slice(),
            b"# branch.head main\x002 R. N... a b c d e R100 new\0",
            b"# branch.head main\x001 M\0",
        ] {
            assert!(parse_status(bad).is_err());
        }
    }
}
