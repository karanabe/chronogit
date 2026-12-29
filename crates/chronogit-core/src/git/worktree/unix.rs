//! Descriptor-relative Unix access, including link-target previews.

use std::ffi::{CStr, CString};
use std::fs::File;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use super::CurrentFile;
use crate::domain::RepoPath;
use crate::git::{GitError, MAX_FILE_BYTES};

pub(in crate::git) fn open_root(root: &Path) -> Result<File, GitError> {
    File::options()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(root)
        .map_err(|source| filesystem_error("open repository root", source))
}

pub(in crate::git) fn open_current_file(
    worktree: &File,
    path: &RepoPath,
) -> Result<CurrentFile, GitError> {
    let mut directory = None;
    let mut components = path.as_bytes().split(|byte| *byte == b'/');
    let final_component = components
        .next_back()
        .ok_or_else(|| GitError::parse("working tree path", "path is empty"))?;
    for component in components {
        let name = component_name(component)?;
        let parent = directory.as_ref().unwrap_or(worktree);
        directory = match open_child(parent, &name, ComponentKind::Directory) {
            Ok(child) => Some(child),
            Err(error) if error.raw_os_error() == Some(libc::ENOENT) => {
                return Ok(CurrentFile::Missing);
            }
            Err(error) if matches!(error.raw_os_error(), Some(libc::ELOOP | libc::ENOTDIR)) => {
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

    let parent = directory.as_ref().unwrap_or(worktree);
    let final_name = component_name(final_component)?;
    let file = match open_child(parent, &final_name, ComponentKind::Final) {
        Ok(file) => file,
        Err(error) if error.raw_os_error() == Some(libc::ELOOP) => {
            let target = read_link(parent, &final_name)
                .map_err(|source| filesystem_error("read working tree symlink", source))?;
            return Ok(CurrentFile::Symlink {
                target: format!("symlink → {}", String::from_utf8_lossy(&target)),
            });
        }
        Err(error) if error.raw_os_error() == Some(libc::ENOENT) => {
            return Ok(CurrentFile::Missing);
        }
        Err(error) if error.raw_os_error() == Some(libc::ENOTDIR) => {
            return Ok(CurrentFile::Unavailable {
                summary: format!("Not a regular working-tree file: {}", path.display()),
            });
        }
        Err(source) => return Err(filesystem_error("open working tree file", source)),
    };

    let metadata = file
        .metadata()
        .map_err(|source| filesystem_error("read working tree file metadata", source))?;
    if !metadata.is_file() {
        return Ok(CurrentFile::Unavailable {
            summary: format!("Not a regular working-tree file: {}", path.display()),
        });
    }
    Ok(CurrentFile::Regular {
        file,
        size: usize::try_from(metadata.len()).unwrap_or(usize::MAX),
    })
}

fn component_name(bytes: &[u8]) -> Result<CString, GitError> {
    CString::new(bytes).map_err(|_| GitError::parse("working tree path", "unexpected NUL"))
}

enum ComponentKind {
    Directory,
    Final,
}

#[allow(unsafe_code)]
fn open_child(parent: &File, name: &CStr, kind: ComponentKind) -> io::Result<File> {
    let extra = match kind {
        ComponentKind::Directory => libc::O_DIRECTORY,
        // A FIFO must not block us before we can reject non-regular files.
        ComponentKind::Final => libc::O_NONBLOCK,
    };
    let flags = libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_CLOEXEC | extra;
    // SAFETY: Both borrows live through the call. Neither flag combination
    // creates a file, so openat requires no mode argument.
    let fd = unsafe { libc::openat(parent.as_raw_fd(), name.as_ptr(), flags) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: openat returned a fresh descriptor and this is its sole owner.
    Ok(unsafe { File::from_raw_fd(fd) })
}

#[allow(unsafe_code)]
fn read_link(parent: &File, name: &CStr) -> io::Result<Vec<u8>> {
    let mut bytes = vec![0u8; 256];
    loop {
        // SAFETY: parent and name remain live. The buffer is writable for
        // exactly the number of bytes passed to readlinkat.
        let count = unsafe {
            libc::readlinkat(
                parent.as_raw_fd(),
                name.as_ptr(),
                bytes.as_mut_ptr().cast(),
                bytes.len(),
            )
        };
        let count = usize::try_from(count).map_err(|_| io::Error::last_os_error())?;
        if count < bytes.len() {
            bytes.truncate(count);
            return Ok(bytes);
        }
        // A full buffer can mean truncation. Reserve one extra byte at the
        // limit so an exact fit is distinguishable from a longer target.
        if count > MAX_FILE_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "symlink target exceeds file limit",
            ));
        }
        bytes.resize((count * 2).min(MAX_FILE_BYTES + 1), 0);
    }
}

fn filesystem_error(operation: &'static str, source: io::Error) -> GitError {
    GitError::Io { operation, source }
}
