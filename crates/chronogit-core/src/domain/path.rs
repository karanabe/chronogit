//! Validated repository roots and repository-relative byte paths.

use std::error::Error;
use std::ffi::OsString;
use std::fmt::{self, Display, Formatter};
use std::path::{Path, PathBuf};

#[cfg(unix)]
use bstr::BString;

#[cfg(unix)]
use std::os::unix::ffi::OsStringExt;

/// An absolute path to the discovered worktree root.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct RepositoryRoot(PathBuf);

/// Error returned when a repository root is not absolute.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RepositoryRootError;

impl Display for RepositoryRootError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("repository root must be absolute")
    }
}

impl Error for RepositoryRootError {}

impl RepositoryRoot {
    /// Creates a repository root after checking that the path is absolute.
    ///
    /// # Errors
    ///
    /// Returns an error for relative paths. Existence and repository membership
    /// are established separately by [`crate::git::GitService::discover`].
    pub fn new(path: PathBuf) -> Result<Self, RepositoryRootError> {
        if path.is_absolute() {
            Ok(Self(path))
        } else {
            Err(RepositoryRootError)
        }
    }

    /// Returns the absolute filesystem path.
    #[must_use]
    pub fn as_path(&self) -> &Path {
        &self.0
    }
}

impl Display for RepositoryRoot {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        self.0.display().fmt(formatter)
    }
}

impl AsRef<Path> for RepositoryRoot {
    fn as_ref(&self) -> &Path {
        self.as_path()
    }
}

impl TryFrom<PathBuf> for RepositoryRoot {
    type Error = RepositoryRootError;

    fn try_from(path: PathBuf) -> Result<Self, Self::Error> {
        Self::new(path)
    }
}

/// A validated path relative to a [`RepositoryRoot`].
///
/// The value retains Git's raw bytes on Unix. It cannot be empty, absolute,
/// contain NUL, or contain empty, `.` or `..` components. Windows accepts UTF-8
/// Git paths with forward slashes and rejects Win32 aliases and device names.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct RepoPath(#[cfg(unix)] BString, #[cfg(windows)] String);

/// A failed [`RepoPath`] validation rule.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RepoPathError {
    /// The path has no components.
    Empty,
    /// The path contains a NUL byte and cannot cross process boundaries.
    ContainsNul,
    /// The path begins at a filesystem root rather than the repository root.
    Absolute,
    /// The path contains an empty, current-directory, or parent component.
    InvalidComponent,
    /// The name is unrepresentable or ambiguous on this operating system.
    UnsupportedName,
}

impl Display for RepoPathError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Empty => "repository path must not be empty",
            Self::ContainsNul => "repository path must not contain NUL",
            Self::Absolute => "repository path must be relative",
            Self::UnsupportedName => "unsupported repository path on this platform",
            Self::InvalidComponent => {
                "repository path must not contain empty, dot, or parent components"
            }
        })
    }
}

impl Error for RepoPathError {}

impl RepoPath {
    /// Validates and stores a repository-relative byte path.
    ///
    /// # Errors
    ///
    /// Returns an error for an empty or absolute path, a NUL byte, or an empty,
    /// current-directory, or parent-directory component.
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, RepoPathError> {
        if bytes.is_empty() {
            return Err(RepoPathError::Empty);
        }
        if bytes.contains(&0) {
            return Err(RepoPathError::ContainsNul);
        }
        if bytes.starts_with(b"/") {
            return Err(RepoPathError::Absolute);
        }
        if bytes
            .split(|byte| *byte == b'/')
            .any(|component| component.is_empty() || matches!(component, b"." | b".."))
        {
            return Err(RepoPathError::InvalidComponent);
        }
        #[cfg(unix)]
        return Ok(Self(BString::from(bytes)));
        #[cfg(windows)]
        {
            let path = String::from_utf8(bytes).map_err(|_| RepoPathError::UnsupportedName)?;
            if path.split('/').any(invalid_windows_component) {
                return Err(RepoPathError::UnsupportedName);
            }
            Ok(Self(path))
        }
    }

    /// Returns the original Git path bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        self.0.as_ref()
    }

    /// Returns a lossy UTF-8 representation intended only for presentation.
    #[must_use]
    pub fn display(&self) -> String {
        String::from_utf8_lossy(self.as_bytes()).into_owned()
    }

    /// Appends a validated child path while preserving raw bytes.
    #[must_use]
    pub fn join(&self, child: &Self) -> Self {
        #[cfg(unix)]
        {
            let mut bytes = self.0.to_vec();
            bytes.push(b'/');
            bytes.extend_from_slice(child.as_bytes());
            Self(BString::from(bytes))
        }
        #[cfg(windows)]
        {
            Self(format!("{}/{}", self.0, child.0))
        }
    }

    /// Returns the exact Git path for use as one operating-system argument.
    #[must_use]
    pub fn to_os_string(&self) -> OsString {
        #[cfg(unix)]
        return OsString::from_vec(self.0.to_vec());
        #[cfg(windows)]
        return OsString::from(&self.0);
    }
}

#[cfg(windows)]
fn invalid_windows_component(part: &str) -> bool {
    if part.ends_with([' ', '.'])
        || part.contains(['\\', ':', '<', '>', '"', '|', '?', '*'])
        || part.bytes().any(|byte| byte < 32)
    {
        return true;
    }
    // A device name still denotes a device with a file extension.
    let stem = part
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end_matches(' ')
        .to_ascii_uppercase();
    matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"))
        .is_some_and(|suffix| {
            matches!(
                suffix,
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
}

impl Display for RepoPath {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        String::from_utf8_lossy(self.as_bytes()).fmt(formatter)
    }
}

impl AsRef<[u8]> for RepoPath {
    fn as_ref(&self) -> &[u8] {
        self.as_bytes()
    }
}

impl TryFrom<Vec<u8>> for RepoPath {
    type Error = RepoPathError;

    fn try_from(bytes: Vec<u8>) -> Result<Self, Self::Error> {
        Self::from_bytes(bytes)
    }
}

impl TryFrom<&[u8]> for RepoPath {
    type Error = RepoPathError;

    fn try_from(bytes: &[u8]) -> Result<Self, Self::Error> {
        Self::from_bytes(bytes.to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::RepoPath;

    #[test]
    fn path_rejects_absolute_and_nul() {
        assert!(RepoPath::from_bytes(Vec::new()).is_err());
        assert!(RepoPath::from_bytes(b"/tmp/file".to_vec()).is_err());
        assert!(RepoPath::from_bytes(b"bad\0path".to_vec()).is_err());
        assert!(RepoPath::from_bytes(b"../outside".to_vec()).is_err());
        assert!(RepoPath::from_bytes(b"src/../outside".to_vec()).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn rejects_windows_escapes_aliases_and_lossy_names() {
        for name in [
            r"..\secret",
            r"a\..\b",
            r"C:\outside",
            "D:relative",
            r"\\server\share",
            r"\\?\C:\file",
            "dir/file:stream",
            "a/.. /file",
            "x.",
            "a/NUL.txt",
            "COM¹",
            "lpt2.foo",
        ] {
            assert!(RepoPath::try_from(name.as_bytes()).is_err(), "{name}");
        }
        assert!(RepoPath::from_bytes(vec![0xff]).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn path_join_preserves_raw_bytes() {
        let parent =
            RepoPath::from_bytes(b"src".to_vec()).unwrap_or_else(|error| panic!("{error}"));
        let child =
            RepoPath::from_bytes(vec![b'f', 0xff]).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(
            parent.join(&child).as_bytes(),
            &[b's', b'r', b'c', b'/', b'f', 0xff]
        );
    }
}
