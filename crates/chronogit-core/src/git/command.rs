//! Closed descriptions of the Git operations `ChronoGit` is allowed to execute.

use std::num::NonZeroUsize;
use std::path::PathBuf;

use crate::domain::{CommitBaseline, CommitPage, ObjectId, RepoPath};

/// A typed Git invocation; branch switching is the only mutation.
///
/// Callers cannot provide arbitrary arguments. [`crate::git::GitRunner`]
/// translates only these variants and adds process-wide protections that
/// disable prompts, pager, color, external diff, textconv, and fsmonitor.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GitCommand {
    /// Enumerate local branch names and the current-branch marker.
    LocalBranches,
    #[cfg(feature = "branch-switch")]
    /// Switch to an existing local branch without discarding local changes.
    SwitchBranch {
        /// Exact local branch obtained from enumeration.
        branch: crate::domain::LocalBranch,
    },
    /// Resolve the worktree root containing a candidate directory.
    Discover {
        /// Root or descendant path supplied at startup.
        start: PathBuf,
    },
    /// Ask whether the discovered repository is bare.
    IsBare,
    /// Test whether `HEAD` resolves in a repository that may be unborn.
    HasHead,
    /// Read porcelain-v2 worktree status with NUL-delimited paths.
    Status,
    /// Read both columns and HEAD with porcelain-v2 branch headers.
    RepositoryStatus,
    /// Compare HEAD with the index (empty tree for an unborn branch).
    StagedDiff {
        /// Destination or current path.
        path: RepoPath,
        /// Source path for a rename or copy.
        original_path: Option<RepoPath>,
    },
    /// Compare one tracked path from the index to the worktree.
    WorktreeDiff {
        /// Repository-relative pathspec.
        path: RepoPath,
    },
    /// Produce a no-index patch for one untracked path.
    UntrackedDiff {
        /// Repository-relative pathspec.
        path: RepoPath,
    },
    /// Read one page of machine-formatted commit summaries.
    Commits {
        /// Validated offset and non-zero maximum result count.
        page: CommitPage,
    },
    /// Enumerate tracked and untracked repository paths.
    RepositoryFiles,
    /// Search working-tree contents for fixed text.
    Grep {
        /// Literal query text, passed as a separate argument.
        query: String,
    },
    /// Read commits that touched one path.
    FileHistory {
        /// Repository-relative pathspec.
        path: RepoPath,
        /// Maximum number of summaries to return.
        limit: NonZeroUsize,
    },
    /// Check the tree entry after a failed blob read.
    RevisionEntry {
        /// Commit to inspect.
        revision: ObjectId,
        /// Literal path within the commit.
        path: RepoPath,
    },
    /// Read one path exactly as stored by an immutable commit.
    RevisionFile {
        /// Commit containing the newer file state.
        revision: ObjectId,
        /// Repository-relative path within the commit tree.
        path: RepoPath,
    },
    /// Read a commit's complete message.
    CommitMessage {
        /// Validated full object ID used as the revision.
        commit: ObjectId,
    },
    /// List paths changed by a commit relative to an explicit baseline.
    ChangedFiles {
        /// Commit shown on the newer side.
        commit: ObjectId,
        /// Empty tree or first parent shown on the older side.
        baseline: CommitBaseline,
    },
    /// Read a patch for one path in a commit comparison.
    CommitDiff {
        /// Commit shown on the newer side.
        commit: ObjectId,
        /// Empty tree or first parent shown on the older side.
        baseline: CommitBaseline,
        /// Repository-relative pathspec.
        path: RepoPath,
    },
    /// List the direct entries of one commit tree object.
    TreeEntries {
        /// Validated tree or commit object ID.
        treeish: ObjectId,
    },
}

impl GitCommand {
    /// Returns a stable operation name used in diagnostics and errors.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Self::LocalBranches => "list local branches",
            #[cfg(feature = "branch-switch")]
            Self::SwitchBranch { .. } => "switch branch",
            Self::Discover { .. } => "discover repository",
            Self::IsBare => "check bare repository",
            Self::HasHead => "check HEAD",
            Self::Status => "read worktree status",
            Self::RepositoryStatus => "read repository status",
            Self::StagedDiff { .. } => "read staged diff",
            Self::WorktreeDiff { .. } => "read worktree diff",
            Self::UntrackedDiff { .. } => "read untracked diff",
            Self::Commits { .. } => "read commit history",
            Self::RepositoryFiles => "list repository files",
            Self::Grep { .. } => "search repository content",
            Self::FileHistory { .. } => "read file history",
            Self::RevisionEntry { .. } => "check revision path",
            Self::RevisionFile { .. } => "read revision file",
            Self::CommitMessage { .. } => "read commit message",
            Self::ChangedFiles { .. } => "read changed files",
            Self::CommitDiff { .. } => "read commit diff",
            Self::TreeEntries { .. } => "read tree entries",
        }
    }
}
