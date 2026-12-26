//! NUL-delimited porcelain v2. A mixed XY record contributes two independent rows.

use crate::domain::{
    ChangeArea, ChangeKind, Head, LocalBranch, ObjectId, RepoPath, RepositoryStatus, WorktreeChange,
};
use crate::git::GitError;

/// Compatibility view for the terminal, excluding the index column.
pub(crate) fn parse_status(input: &[u8]) -> Result<Vec<WorktreeChange>, GitError> {
    let mut changes = parse_changes(input)?;
    changes.retain(|change| change.area() != ChangeArea::Staged);
    Ok(changes)
}

pub(crate) fn parse_repository_status(mut input: &[u8]) -> Result<RepositoryStatus, GitError> {
    let mut oid = None;
    let mut name = None;
    while input.starts_with(b"# ") {
        let end = input
            .iter()
            .position(|&b| b == 0)
            .ok_or_else(|| GitError::parse("status", "unterminated header"))?;
        let header = &input[..end];
        input = &input[end + 1..];
        if let Some(value) = header.strip_prefix(b"# branch.oid ") {
            oid = Some(value);
        } else if let Some(value) = header.strip_prefix(b"# branch.head ") {
            name = Some(value);
        }
    }
    let oid = oid.ok_or_else(|| GitError::parse("status", "missing branch.oid"))?;
    let name = name.ok_or_else(|| GitError::parse("status", "missing branch.head"))?;
    let commit = || {
        std::str::from_utf8(oid)
            .ok()
            .and_then(|value| ObjectId::parse(value).ok())
            .ok_or_else(|| GitError::parse("status", "invalid HEAD object ID"))
    };
    let head = if name == b"(detached)" {
        Head::Detached(commit()?)
    } else {
        let branch = LocalBranch::from_ref(&[b"refs/heads/".as_slice(), name].concat(), true)
            .ok_or_else(|| GitError::parse("status", "invalid branch name"))?;
        if oid == b"(initial)" {
            Head::Unborn(branch)
        } else {
            Head::Branch {
                branch,
                commit: commit()?,
            }
        }
    };
    Ok(RepositoryStatus {
        head,
        changes: parse_changes(input)?,
    })
}

fn parse_changes(input: &[u8]) -> Result<Vec<WorktreeChange>, GitError> {
    if !input.is_empty() && !input.ends_with(&[0]) {
        return Err(GitError::parse("status", "unterminated record"));
    }
    let mut records = input.split(|byte| *byte == 0);
    let mut changes = Vec::new();
    while let Some(record) = records.next() {
        let (fields, rename) = match record {
            [] | [b'!', b' ', ..] => continue,
            [b'?', b' ', path @ ..] => {
                changes.push(WorktreeChange::new(
                    repo_path(path, "untracked path")?,
                    None,
                    ChangeKind::Untracked,
                ));
                continue;
            }
            [b'u', b' ', ..] => {
                changes.push(WorktreeChange::new(
                    status_path(record, 11)?,
                    None,
                    ChangeKind::Unmerged,
                ));
                continue;
            }
            [b'1', b' ', ..] => (9, false),
            [b'2', b' ', ..] => (10, true),
            _ => return Err(GitError::parse("status", "unknown porcelain v2 record")),
        };
        let [_, _, x, y, b' ', ..] = *record else {
            return Err(GitError::parse("status", "missing XY status"));
        };
        let path = status_path(record, fields)?;
        let original = if rename {
            let bytes = records
                .next()
                .ok_or_else(|| GitError::parse("status", "missing rename source"))?;
            Some(repo_path(bytes, "rename source")?)
        } else {
            None
        };
        for (column, staged) in [(x, true), (y, false)] {
            if column == b'.' {
                continue;
            }
            let kind = kind_from_status(column)?;
            let source = if matches!(kind, ChangeKind::Renamed | ChangeKind::Copied) {
                Some(
                    original
                        .clone()
                        .ok_or_else(|| GitError::parse("status", "missing rename source"))?,
                )
            } else {
                None
            };
            changes.push(if staged {
                WorktreeChange::staged(path.clone(), source, kind)
            } else {
                WorktreeChange::new(path.clone(), source, kind)
            });
        }
    }
    Ok(changes)
}

fn status_path(record: &[u8], fields: usize) -> Result<RepoPath, GitError> {
    let path = record
        .splitn(fields, |byte| *byte == b' ')
        .nth(fields - 1)
        .ok_or_else(|| GitError::parse("status", "missing status path"))?;
    repo_path(path, "status path")
}

fn repo_path(bytes: &[u8], context: &'static str) -> Result<RepoPath, GitError> {
    RepoPath::from_bytes(bytes.to_vec())
        .map_err(|detail| GitError::parse("status", format!("invalid {context}: {detail}")))
}

fn kind_from_status(status: u8) -> Result<ChangeKind, GitError> {
    match status {
        b'M' => Ok(ChangeKind::Modified),
        b'A' => Ok(ChangeKind::Added),
        b'D' => Ok(ChangeKind::Deleted),
        b'R' => Ok(ChangeKind::Renamed),
        b'C' => Ok(ChangeKind::Copied),
        b'T' => Ok(ChangeKind::TypeChanged),
        b'U' => Ok(ChangeKind::Unmerged),
        other => Err(GitError::parse(
            "status",
            format!("unknown worktree status {other:?}"),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_repository_status, parse_status};
    use crate::domain::ChangeKind;

    #[test]
    fn excludes_staged_only_and_parses_untracked_and_rename() {
        let input = b"1 M. N... 100644 100644 100644 abc def staged.txt\0\
1 .M N... 100644 100644 100644 abc def modified.txt\0\
2 .R N... 100644 100644 100644 abc def R100 new name.txt\0old name.txt\0\
? new.txt\0";
        let changes = parse_status(input).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(changes.len(), 3);
        assert_eq!(changes[0].kind(), ChangeKind::Modified);
        assert_eq!(changes[1].kind(), ChangeKind::Renamed);
        assert_eq!(changes[2].kind(), ChangeKind::Untracked);
    }

    #[test]
    fn rejects_incomplete_status_and_inconsistent_head() {
        assert!(parse_repository_status(b"# branch.head main\0").is_err());
        assert!(
            parse_repository_status(b"# branch.oid (initial)\0# branch.head (detached)\0").is_err()
        );
        assert!(
            parse_repository_status(b"# branch.oid (initial)\0# branch.head main\0? partial")
                .is_err()
        );
        assert!(parse_status(b"1 X. N... 100644 100644 100644 abc def file\0").is_err());
    }

    #[test]
    fn rejects_unknown_or_incomplete_records() {
        assert!(parse_status(b"1 .X N... 100644 100644 100644 abc def file\0").is_err());
        assert!(parse_status(b"2 .R incomplete\0").is_err());
        assert!(parse_status(b"x unsupported\0").is_err());
    }
}
