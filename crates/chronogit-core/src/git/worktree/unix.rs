//! Descriptor-relative Unix access, including link-target previews.

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::Path;

use rustix::fs::{FileType, Mode, OFlags};
use rustix::io::Errno;

use super::CurrentFile;
use crate::domain::RepoPath;
use crate::git::GitError;

pub(in crate::git) fn open_root(root: &Path) -> Result<File, GitError> {
    let worktree = rustix::fs::open(
        root,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|source| filesystem_error("open repository root", source))?;
    Ok(File::from(worktree))
}

pub(in crate::git) fn open_current_file(
    worktree: &File,
    path: &RepoPath,
) -> Result<CurrentFile, GitError> {
    let directory_flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let mut directory = rustix::io::dup(worktree)
        .map_err(|source| filesystem_error("duplicate repository root", source))?;

    let mut components = path.as_bytes().split(|byte| *byte == b'/');
    let final_component = components
        .next_back()
        .ok_or_else(|| GitError::parse("working tree path", "path is empty"))?;
    for component in components {
        let name = OsStr::from_bytes(component);
        directory = match rustix::fs::openat(&directory, name, directory_flags, Mode::empty()) {
            Ok(descriptor) => descriptor,
            Err(Errno::NOENT) => {
                return Ok(CurrentFile::Missing);
            }
            Err(Errno::LOOP | Errno::NOTDIR) => {
                return Ok(CurrentFile::Unavailable {
                    summary: format!(
                        "Path contains a symbolic link or non-directory component: {}",
                        path.display()
                    ),
                });
            }
            Err(source) => {
                return Err(filesystem_error(
                    "open working tree directory component",
                    source,
                ));
            }
        };
    }

    let final_name = OsStr::from_bytes(final_component);
    let descriptor = match rustix::fs::openat(
        &directory,
        final_name,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    ) {
        Ok(descriptor) => descriptor,
        Err(Errno::LOOP) => {
            let target = rustix::fs::readlinkat(&directory, final_name, Vec::new())
                .map_err(|source| filesystem_error("read working tree symlink", source))?;
            let target = OsString::from_vec(target.as_bytes().to_vec());
            return Ok(CurrentFile::Symlink {
                target: format!("symlink → {}", target.to_string_lossy()),
            });
        }
        Err(Errno::NOENT) => {
            return Ok(CurrentFile::Missing);
        }
        Err(Errno::NOTDIR) => {
            return Ok(CurrentFile::Unavailable {
                summary: format!("Not a regular working-tree file: {}", path.display()),
            });
        }
        Err(source) => return Err(filesystem_error("open working tree file", source)),
    };

    let metadata = rustix::fs::fstat(&descriptor)
        .map_err(|source| filesystem_error("read working tree file metadata", source))?;
    if !FileType::from_raw_mode(metadata.st_mode).is_file() {
        return Ok(CurrentFile::Unavailable {
            summary: format!("Not a regular working-tree file: {}", path.display()),
        });
    }
    Ok(CurrentFile::Regular {
        file: File::from(descriptor),
        size: usize::try_from(metadata.st_size).unwrap_or(usize::MAX),
    })
}

fn filesystem_error(operation: &'static str, source: Errno) -> GitError {
    GitError::Io {
        operation,
        source: source.into(),
    }
}
