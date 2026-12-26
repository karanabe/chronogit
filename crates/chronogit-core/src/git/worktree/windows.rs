//! Open one component at a time, relative to an already verified directory.
//! The standard library supports opening reparse points but lacks handle-relative
//! opens. Keep the native call here and transfer ownership immediately to File.

use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::path::Path;

use windows_sys::Wdk::Foundation::OBJECT_ATTRIBUTES;
use windows_sys::Wdk::Storage::FileSystem::{
    FILE_OPEN_REPARSE_POINT, FILE_SYNCHRONOUS_IO_NONALERT, NtOpenFile,
};
use windows_sys::Win32::Foundation::{OBJ_CASE_INSENSITIVE, RtlNtStatusToDosError, UNICODE_STRING};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_GENERIC_READ, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_TYPE_DISK, GetFileType,
};
use windows_sys::Win32::System::IO::IO_STATUS_BLOCK;

use super::CurrentFile;
use crate::domain::RepoPath;
use crate::git::GitError;

pub(in crate::git) fn open_root(root: &Path) -> Result<File, GitError> {
    let file = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(root)
        .map_err(|source| GitError::Io {
            operation: "open repository root",
            source,
        })?;
    let metadata = metadata(&file)?;
    if !metadata.is_dir() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(GitError::Unsupported("unsafe worktree root".into()));
    }
    Ok(file)
}

fn metadata(file: &File) -> Result<std::fs::Metadata, GitError> {
    file.metadata().map_err(|source| GitError::Io {
        operation: "read working tree file metadata",
        source,
    })
}

pub(in crate::git) fn open_current_file(
    root: &File,
    path: &RepoPath,
) -> Result<CurrentFile, GitError> {
    let name = std::str::from_utf8(path.as_bytes())
        .map_err(|_| GitError::parse("working tree path", "invalid UTF-8"))?;
    let mut parent = None;
    let mut parts = name.split('/').peekable();
    while let Some(part) = parts.next() {
        let file = match open_child(parent.as_ref().unwrap_or(root), part) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(CurrentFile::Missing);
            }
            Err(source) => {
                return Err(GitError::Io {
                    operation: "open working tree component",
                    source,
                });
            }
        };
        let info = metadata(&file)?;
        if info.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            break;
        }
        if parts.peek().is_none() {
            // SAFETY: file owns this live handle for the entire call.
            if info.is_file() && unsafe { GetFileType(file.as_raw_handle()) } == FILE_TYPE_DISK {
                return Ok(CurrentFile::Regular {
                    file,
                    size: usize::try_from(info.len()).unwrap_or(usize::MAX),
                });
            }
            break;
        }
        if !info.is_dir() {
            break;
        }
        parent = Some(file);
    }
    Ok(CurrentFile::Unavailable {
        summary: format!(
            "Reparse point or non-regular working-tree path: {}",
            path.display()
        ),
    })
}

// Only called with one validated RepoPath component. No intermediate names
// can be reparsed between checking a directory and opening its child.
fn open_child(parent: &File, part: &str) -> io::Result<File> {
    let mut wide: Vec<u16> = part.encode_utf16().collect();
    let len = u16::try_from(size_of_val(wide.as_slice()))
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "component too long"))?;
    let name = UNICODE_STRING {
        Length: len,
        MaximumLength: len,
        Buffer: wide.as_mut_ptr(),
    };
    let attributes = OBJECT_ATTRIBUTES {
        Length: size_of::<OBJECT_ATTRIBUTES>() as u32,
        RootDirectory: parent.as_raw_handle(),
        ObjectName: &name,
        Attributes: OBJ_CASE_INSENSITIVE,
        ..Default::default()
    };
    let mut handle = std::ptr::null_mut();
    let mut status_block = IO_STATUS_BLOCK::default();
    // SAFETY: parent and the counted UTF-16 buffer outlive this synchronous
    // call. Both output pointers are writable and do not alias any input.
    let status = unsafe {
        NtOpenFile(
            &mut handle,
            FILE_GENERIC_READ,
            &attributes,
            &mut status_block,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            FILE_OPEN_REPARSE_POINT | FILE_SYNCHRONOUS_IO_NONALERT,
        )
    };
    if status < 0 {
        // SAFETY: the mapping function takes a scalar NTSTATUS and no pointers.
        let code = unsafe { RtlNtStatusToDosError(status) };
        return Err(io::Error::from_raw_os_error(code as i32));
    }
    // SAFETY: NtOpenFile succeeded and returned a unique owned file handle.
    Ok(unsafe { File::from_raw_handle(handle) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_system_profile_junction_before_descending() -> Result<(), Box<dyn std::error::Error>>
    {
        let users = std::path::PathBuf::from(std::env::var_os("PUBLIC").ok_or("missing PUBLIC")?)
            .parent()
            .ok_or("no profiles directory")?
            .to_owned();
        let root = open_root(&users)?;
        for link in ["Default User", "All Users"] {
            assert_ne!(
                std::fs::symlink_metadata(users.join(link))?.file_attributes()
                    & FILE_ATTRIBUTE_REPARSE_POINT,
                0
            );
            let path =
                RepoPath::from_bytes(format!("{link}/chronogit-nonexistent.txt").into_bytes())?;
            match open_current_file(&root, &path) {
                Ok(CurrentFile::Unavailable { .. }) => {}
                Err(GitError::Io { source, .. })
                    if source.kind() == io::ErrorKind::PermissionDenied => {}
                _ => panic!("followed {link}"),
            }
        }
        Ok(())
    }
}
