//! Open paths relative to a pinned worktree. Never reopen a checked file by name.

use std::fs::File;

#[cfg(unix)]
mod unix;
#[cfg(windows)]
#[allow(unsafe_code)]
mod windows;
#[cfg(unix)]
pub(super) use unix::{open_current_file, open_root};
#[cfg(windows)]
pub(super) use windows::{open_current_file, open_root};

pub(super) enum CurrentFile {
    Regular {
        file: File,
        size: usize,
    },
    #[cfg(unix)]
    Symlink {
        target: String,
    },
    Missing,
    Unavailable {
        summary: String,
    },
}

#[cfg(test)]
mod tests {
    use super::{CurrentFile, open_current_file, open_root};
    use crate::domain::RepoPath;
    use std::fs;
    use std::io::Read;

    #[cfg(unix)]
    #[test]
    fn reads_complete_link_targets_across_buffer_sizes() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let root = open_root(dir.path())?;
        fs::create_dir(dir.path().join("nested"))?;
        for target in ["a/".repeat(128), "a/".repeat(256) + "b"] {
            let name = format!("nested/link-{}", target.len());
            std::os::unix::fs::symlink(&target, dir.path().join(&name))?;
            let path = RepoPath::try_from(name.as_bytes())?;
            let CurrentFile::Symlink { target: preview } = open_current_file(&root, &path)? else {
                panic!("expected a symlink preview");
            };
            assert_eq!(preview, format!("symlink → {target}"));
        }
        Ok(())
    }

    #[test]
    fn replacement_cannot_redirect_an_open_read() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let root = open_root(dir.path())?;
        let original = dir.path().join("file");
        fs::write(&original, b"original")?;
        let path = RepoPath::try_from(b"file".as_slice())?;
        let CurrentFile::Regular { mut file, .. } = open_current_file(&root, &path)? else {
            panic!("expected ordinary file");
        };
        match fs::rename(&original, dir.path().join("moved")) {
            Ok(()) => fs::write(original, b"replacement")?,
            #[cfg(windows)]
            Err(error) if matches!(error.raw_os_error(), Some(5 | 32)) => {}
            Err(error) => return Err(error.into()),
        }
        let mut contents = String::new();
        file.read_to_string(&mut contents)?;
        assert_eq!(contents, "original");
        Ok(())
    }
}
