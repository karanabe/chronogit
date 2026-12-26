//! Working-tree and historical file revisions.

use std::fmt::{self, Display, Formatter};

use crate::domain::ObjectId;

/// The repository snapshot from which a complete source file is read.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum FileRevision {
    /// The current working-tree file.
    WorkingTree,
    /// The file as stored by one immutable commit.
    Commit(ObjectId),
}

impl FileRevision {
    /// Returns a short display label suitable for a viewer title.
    #[must_use]
    pub fn display(&self) -> String {
        self.to_string()
    }
}

impl Display for FileRevision {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::WorkingTree => formatter.write_str("working tree"),
            Self::Commit(commit) => write!(formatter, "commit {}", commit.short()),
        }
    }
}
