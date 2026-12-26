//! Domain-level repository operations built on the typed Git runner boundary.

use std::fs::File;
use std::io::Read;
use std::num::NonZeroUsize;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(unix)]
use std::os::unix::ffi::OsStringExt;

use super::worktree::{CurrentFile, open_current_file, open_root};
use bstr::ByteSlice;

use crate::domain::{
    ChangeArea, ChangedFile, CommitBaseline, CommitMessage, CommitPage, CommitSummary,
    DiffDocument, DiffTarget, FileDocument, FileRevision, LocalBranch, ObjectId, RepoPath,
    RepositoryRoot, RepositoryStatus, SearchHit, TextFileDocument, TreeEntry, UnavailableReason,
    WorktreeChange, WorktreeDiffKind,
};
use crate::git::parse::{
    parse_changed_files, parse_commits, parse_file_paths, parse_grep_matches, parse_patch,
    parse_repository_status, parse_status, parse_tree_entries,
};
use crate::git::{CommandOutput, GitCommand, GitError, GitRunner, OutputCompleteness};

const MAX_FILE_BYTES: usize = 8 * 1024 * 1024;
const FILE_READ_WITH_TRUNCATION_SENTINEL: u64 = MAX_FILE_BYTES as u64 + 1;
const REVISION_NOT_FOUND_EXIT_CODE: i32 = 1;
const GREP_NO_MATCH_EXIT_CODE: i32 = 1;
const OBJECT_NOT_FOUND_EXIT_CODE: i32 = 128;
const DIFF_DIFFERENCES_EXIT_CODE: i32 = 1;

#[derive(Clone, Copy)]
enum SourceRetention {
    DisplayOnly,
    RetainExact,
}

impl SourceRetention {
    const fn retains_exact_source(self) -> bool {
        matches!(self, Self::RetainExact)
    }
}

/// Browsing access. Exact, complete UTF-8 is retained by default.
/// This type has no switch method, even with the `branch-switch` feature.
///
/// ```compile_fail
/// use chronogit_core::{domain::LocalBranch, git::ReadOnlyRepository};
/// fn cannot_switch(repo: &ReadOnlyRepository, branch: &LocalBranch) {
///     repo.switch_branch(branch);
/// }
/// ```
pub type ReadOnlyRepository<R = crate::git::SystemGitRunner> = Repository<R, false>;

/// Compatibility API for the TUI. With `branch-switch` this also permits
/// explicit switches. Call [`Self::enable_exact_source`] to retain original text.
pub type GitService<R> = Repository<R, true>;

/// A discovered, non-bare repository accessed through a [`GitRunner`].
///
/// The service owns the absolute worktree root and is the only component that
/// combines typed commands, bounded output, parsers, and domain comparison
/// policy. Explicit local-branch switching is its only repository mutation.
#[derive(Debug)]
pub struct Repository<R, const CAN_SWITCH: bool> {
    runner: R,
    root: RepositoryRoot,
    worktree: File,
    retain_exact_source: AtomicBool,
}

impl<R: GitRunner, const CAN_SWITCH: bool> Repository<R, CAN_SWITCH> {
    /// Resolves `start` to a non-bare worktree and constructs its service.
    ///
    /// `start` may be the worktree root or any directory beneath it.
    ///
    /// # Errors
    ///
    /// Returns an error when the path cannot be canonicalized, is not a
    /// directory, is outside a Git worktree, is bare, or when Git returns
    /// malformed, truncated, or unsuccessful discovery output.
    pub fn discover(runner: R, start: &Path) -> Result<Self, GitError> {
        let start = start.canonicalize().map_err(|source| GitError::Io {
            operation: "resolve repository path",
            source,
        })?;
        if !start.is_dir() {
            return Err(GitError::Unsupported(format!(
                "repository path is not a directory: {}",
                start.display()
            )));
        }
        let output = runner.run(None, &GitCommand::Discover { start })?;
        ensure_complete(&output, "discover repository")?;
        ensure_success(&output, "discover repository")?;
        // rev-parse appends one LF; any preceding CR/LF bytes belong to the
        // Unix path and must survive repository-root validation unchanged.
        let raw = output
            .stdout()
            .strip_suffix(b"\n")
            .unwrap_or(output.stdout());
        if raw.is_empty() {
            return Err(GitError::parse(
                "repository root",
                "Git returned an empty path",
            ));
        }
        #[cfg(unix)]
        let path = std::path::PathBuf::from(std::ffi::OsString::from_vec(raw.to_vec()));
        #[cfg(windows)]
        let path = std::path::PathBuf::from(
            std::str::from_utf8(raw.strip_suffix(b"\r").unwrap_or(raw))
                .map_err(|_| GitError::parse("repository root", "invalid UTF-8 path"))?,
        );
        let root = RepositoryRoot::new(path)
            .map_err(|detail| GitError::parse("repository root", detail.to_string()))?;
        let bare = runner.run(Some(&root), &GitCommand::IsBare)?;
        ensure_complete(&bare, "check bare repository")?;
        ensure_success(&bare, "check bare repository")?;
        if trim_newline(bare.stdout()) == b"true" {
            return Err(GitError::Unsupported(format!(
                "bare repositories are not supported by ChronoGit v{}",
                env!("CARGO_PKG_VERSION")
            )));
        }
        let worktree = open_root(root.as_path())?;
        Ok(Self {
            runner,
            root,
            worktree,
            retain_exact_source: AtomicBool::new(!CAN_SWITCH),
        })
    }

    /// Enables retention of complete UTF-8 originals for subsequent reads.
    pub fn enable_exact_source(&self) {
        self.retain_exact_source.store(true, Ordering::Relaxed);
    }

    /// Returns the absolute root of the discovered working tree.
    #[must_use]
    pub fn root(&self) -> &RepositoryRoot {
        &self.root
    }

    /// Lists existing local branches in name order, marking the current branch.
    ///
    /// Detached HEAD has no current marker; an empty repository has no branches.
    ///
    /// # Errors
    /// Returns an error for unsuccessful, truncated, or malformed Git output.
    pub fn local_branches(&self) -> Result<Vec<LocalBranch>, GitError> {
        let output = self
            .runner
            .run(Some(&self.root), &GitCommand::LocalBranches)?;
        ensure_complete(&output, "list local branches")?;
        ensure_success(&output, "list local branches")?;
        if output.stdout().is_empty() {
            return Ok(Vec::new());
        }
        let records = output
            .stdout()
            .strip_suffix(b"\n")
            .ok_or_else(|| GitError::parse("local branches", "missing record terminator"))?;
        records
            .split(|byte| *byte == b'\n')
            .map(|record| {
                let (marker, reference) = record
                    .split_once_str(b"\0")
                    .ok_or_else(|| GitError::parse("local branches", "missing branch name"))?;
                if !matches!(marker, b"*" | b" ") {
                    return Err(GitError::parse("local branches", "invalid current marker"));
                }
                LocalBranch::from_ref(reference, marker == b"*")
                    .ok_or_else(|| GitError::parse("local branches", "invalid local reference"))
            })
            .collect()
    }

    /// Reads HEAD, the current branch and all staged, unstaged and untracked
    /// changes together. A partially staged file appears once per changed side.
    ///
    /// # Errors
    /// Fails for unsuccessful, incomplete or malformed status output.
    pub fn status(&self) -> Result<RepositoryStatus, GitError> {
        let command = GitCommand::RepositoryStatus;
        let output = self.runner.run(Some(&self.root), &command)?;
        ensure_complete(&output, command.kind())?;
        ensure_success(&output, command.kind())?;
        parse_repository_status(output.stdout())
    }

    /// Reads unstaged tracked and untracked worktree changes.
    ///
    /// Inclusion follows the worktree side of porcelain-v2 XY status, so a
    /// staged-only path is intentionally omitted.
    ///
    /// # Errors
    ///
    /// Returns an error when Git cannot read status, bounded output is
    /// incomplete, or a porcelain record is malformed.
    pub fn changes(&self) -> Result<Vec<WorktreeChange>, GitError> {
        let output = self.runner.run(Some(&self.root), &GitCommand::Status)?;
        ensure_complete(&output, "read worktree status")?;
        ensure_success(&output, "read worktree status")?;
        parse_status(output.stdout())
    }

    /// Reads one validated, non-empty page of commit summaries.
    ///
    /// An unborn `HEAD` is a valid empty history. Parent order and complete
    /// object IDs are retained for graph rendering and baseline selection.
    ///
    /// # Errors
    ///
    /// Returns an error when Git execution fails, bounded output is incomplete,
    /// or a commit record is malformed.
    pub fn commits(&self, page: CommitPage) -> Result<Vec<CommitSummary>, GitError> {
        if !self.has_head()? {
            return Ok(Vec::new());
        }
        let output = self
            .runner
            .run(Some(&self.root), &GitCommand::Commits { page })?;
        ensure_complete(&output, "read commit history")?;
        ensure_success(&output, "read commit history")?;
        parse_commits(output.stdout())
    }

    fn has_head(&self) -> Result<bool, GitError> {
        let head = self.runner.run(Some(&self.root), &GitCommand::HasHead)?;
        ensure_complete(&head, "check HEAD")?;
        if !head.success() && head.code() == Some(REVISION_NOT_FOUND_EXIT_CODE) {
            return Ok(false);
        }
        ensure_success(&head, "check HEAD")?;
        Ok(true)
    }

    /// Searches tracked and untracked path names using smart-case substring matching.
    ///
    /// Queries containing an uppercase character are case-sensitive; all other
    /// queries use Unicode lowercase matching. An empty query returns every path.
    ///
    /// # Errors
    ///
    /// Returns an error when Git cannot enumerate files, output crosses its
    /// limit, or the NUL-delimited path list is malformed.
    pub fn search_files(&self, query: &str) -> Result<Vec<SearchHit>, GitError> {
        let mut files = self
            .repository_files()?
            .into_iter()
            .map(SearchHit::file)
            .collect::<Vec<_>>();
        let case_sensitive = query.chars().any(char::is_uppercase);
        let folded_query = (!case_sensitive).then(|| query.to_lowercase());
        files.retain(|hit| {
            let path = hit.path().display();
            if case_sensitive {
                path.contains(query)
            } else {
                path.to_lowercase()
                    .contains(folded_query.as_deref().unwrap_or_default())
            }
        });
        Ok(files)
    }

    /// Lists tracked and untracked working-tree file paths.
    ///
    /// Ignored files are omitted according to Git's standard exclude rules.
    /// The result retains repository-relative path bytes on Unix and is used by
    /// both file search and the code-viewer tree.
    ///
    /// # Errors
    ///
    /// Returns an error when Git cannot enumerate files, output crosses its
    /// limit, or the NUL-delimited path list is malformed.
    pub fn repository_files(&self) -> Result<Vec<RepoPath>, GitError> {
        let output = self
            .runner
            .run(Some(&self.root), &GitCommand::RepositoryFiles)?;
        ensure_complete(&output, "list repository files")?;
        ensure_success(&output, "list repository files")?;
        parse_file_paths(output.stdout())
    }

    /// Searches non-binary working-tree contents for literal `query` text.
    ///
    /// An empty query or Git's no-match status returns an empty result rather
    /// than an error. Matches include repository path, one-based line, and a
    /// bounded preview. Windows scans the Git file list through checked handles.
    ///
    /// # Errors
    ///
    /// Returns an error for Git execution failures other than no-match,
    /// truncated output, or malformed match records.
    pub fn search_content(&self, query: &str) -> Result<Vec<SearchHit>, GitError> {
        if query.is_empty() {
            return Ok(Vec::new());
        }
        let output = self.runner.run(
            Some(&self.root),
            &GitCommand::Grep {
                query: query.to_owned(),
            },
        )?;
        ensure_complete(&output, "search repository content")?;
        if !output.success()
            && output.code() == Some(GREP_NO_MATCH_EXIT_CODE)
            && output.stderr().is_empty()
        {
            return Ok(Vec::new());
        }
        ensure_success(&output, "search repository content")?;
        parse_grep_matches(output.stdout())
    }

    /// Reads at most `limit` commits that touched `path`. An unborn HEAD yields an empty list.
    ///
    /// # Errors
    ///
    /// Returns an error when Git execution fails, output is incomplete, or a
    /// commit record is malformed.
    pub fn file_history(
        &self,
        path: &RepoPath,
        limit: NonZeroUsize,
    ) -> Result<Vec<CommitSummary>, GitError> {
        if !self.has_head()? {
            return Ok(Vec::new());
        }
        let output = self.runner.run(
            Some(&self.root),
            &GitCommand::FileHistory {
                path: path.clone(),
                limit,
            },
        )?;
        ensure_complete(&output, "read file history")?;
        ensure_success(&output, "read file history")?;
        parse_commits(output.stdout())
    }

    /// Reads current working-tree content without following symbolic links in
    /// any path component.
    ///
    /// Regular-file reads are capped at 8 MiB. A NUL byte classifies the result
    /// as binary, missing or special files become an unavailable document, and
    /// a final Unix symbolic link returns its target. Windows rejects reparse points.
    ///
    /// # Errors
    ///
    /// Returns an error when metadata, link-target, open, or read operations fail
    /// for reasons other than a missing path or a rejected intermediate link.
    pub fn file_content(&self, path: &RepoPath) -> Result<FileDocument, GitError> {
        let (mut file, size) = match open_current_file(&self.worktree, path)? {
            CurrentFile::Regular { file, size } => (file, size),
            CurrentFile::Missing => {
                return Ok(FileDocument::Unavailable {
                    reason: UnavailableReason::Missing,
                    summary: format!(
                        "File does not exist in the current working tree: {}",
                        path.display()
                    ),
                });
            }
            #[cfg(unix)]
            CurrentFile::Symlink { target } => return Ok(FileDocument::Symlink { target }),
            CurrentFile::Unavailable { summary } => {
                return Ok(FileDocument::Unavailable {
                    reason: UnavailableReason::NonRegular,
                    summary,
                });
            }
        };
        let mut bytes = Vec::with_capacity(size.min(MAX_FILE_BYTES));
        file.by_ref()
            .take(FILE_READ_WITH_TRUNCATION_SENTINEL)
            .read_to_end(&mut bytes)
            .map_err(|source| GitError::Io {
                operation: "read working tree file",
                source,
            })?;
        let truncated = bytes.len() > MAX_FILE_BYTES;
        bytes.truncate(MAX_FILE_BYTES);
        let completeness = OutputCompleteness::from_truncated(truncated);
        let retention = if self.retain_exact_source.load(Ordering::Relaxed) {
            SourceRetention::RetainExact
        } else {
            SourceRetention::DisplayOnly
        };
        Ok(decode_file_document(&bytes, completeness, path, retention))
    }

    /// Reads a bounded source file from the working tree or an immutable commit.
    ///
    /// Revision reads use a validated object ID and repository path through the
    /// closed Git command boundary. Like working-tree reads, retained output is
    /// capped at 8 MiB. Only complete UTF-8 can produce an exact source.
    ///
    /// # Errors
    ///
    /// Returns an error when Git cannot read a requested commit path or when its
    /// diagnostic stream is incomplete.
    pub fn source_file(
        &self,
        revision: &FileRevision,
        path: &RepoPath,
    ) -> Result<FileDocument, GitError> {
        let revision = match revision {
            FileRevision::WorkingTree => return self.file_content(path),
            FileRevision::Commit(revision) => revision,
        };
        let command = GitCommand::RevisionFile {
            revision: revision.clone(),
            path: path.clone(),
        };
        let output = self.runner.run(Some(&self.root), &command)?;
        if output.stderr_truncated() {
            return Err(GitError::OutputLimit {
                operation: command.kind(),
            });
        }
        if !output.success()
            && !output.stdout_truncated()
            && output.code() == Some(OBJECT_NOT_FOUND_EXIT_CODE)
            && output.stdout().is_empty()
        {
            // Exit 128 can also mean an invalid revision, a broken object or
            // a directory. Check the tree before classifying the path as missing.
            let check = GitCommand::RevisionEntry {
                revision: revision.clone(),
                path: path.clone(),
            };
            let entry = self.runner.run(Some(&self.root), &check)?;
            ensure_complete(&entry, check.kind())?;
            ensure_success(&entry, check.kind())?;
            let entries = parse_tree_entries(entry.stdout())?;
            if entries.is_empty() {
                return Ok(FileDocument::Unavailable {
                    reason: UnavailableReason::Missing,
                    summary: format!(
                        "File does not exist in {}: {}",
                        revision.short(),
                        path.display()
                    ),
                });
            }
            if matches!(
                entries[0].kind(),
                crate::domain::TreeKind::Directory | crate::domain::TreeKind::Submodule
            ) {
                return Ok(FileDocument::Unavailable {
                    reason: UnavailableReason::NonRegular,
                    summary: format!("Not a file in {}: {}", revision.short(), path.display()),
                });
            }
        }
        if !output.success() && !output.stdout_truncated() {
            ensure_success(&output, command.kind())?;
        }
        let completeness = OutputCompleteness::from_truncated(output.stdout_truncated());
        let retention = if self.retain_exact_source.load(Ordering::Relaxed) {
            SourceRetention::RetainExact
        } else {
            SourceRetention::DisplayOnly
        };
        Ok(decode_file_document(
            output.stdout(),
            completeness,
            path,
            retention,
        ))
    }

    /// Reads the complete subject and body of `commit`.
    ///
    /// Invalid UTF-8 is replaced only at this presentation-oriented text
    /// boundary; object identifiers remain validated full hexadecimal values.
    ///
    /// # Errors
    ///
    /// Returns an error when Git execution fails or either output stream is
    /// incomplete.
    pub fn commit_message(&self, commit: &ObjectId) -> Result<CommitMessage, GitError> {
        let output = self.runner.run(
            Some(&self.root),
            &GitCommand::CommitMessage {
                commit: commit.clone(),
            },
        )?;
        ensure_complete(&output, "read commit message")?;
        ensure_success(&output, "read commit message")?;
        Ok(CommitMessage::new(
            output.stdout().to_str_lossy().into_owned(),
        ))
    }

    /// Lists paths changed by `commit` relative to `baseline`.
    ///
    /// # Errors
    ///
    /// Returns an error when Git execution fails, output is incomplete, or a
    /// NUL-delimited name-status record is malformed.
    pub fn changed_files(
        &self,
        commit: &ObjectId,
        baseline: &CommitBaseline,
    ) -> Result<Vec<ChangedFile>, GitError> {
        let output = self.runner.run(
            Some(&self.root),
            &GitCommand::ChangedFiles {
                commit: commit.clone(),
                baseline: baseline.clone(),
            },
        )?;
        ensure_complete(&output, "read changed files")?;
        ensure_success(&output, "read changed files")?;
        parse_changed_files(output.stdout())
    }

    /// Compares the side represented by one [`Self::status`] row. For staged
    /// renames Git receives both paths so it can preserve rename metadata.
    ///
    /// # Errors
    /// Returns the same process and limit errors as [`Self::diff`].
    pub fn change_diff(&self, change: &WorktreeChange) -> Result<DiffDocument, GitError> {
        if change.area() == ChangeArea::Staged {
            return self.read_patch(GitCommand::StagedDiff {
                path: change.path().clone(),
                original_path: change.original_path().cloned(),
            });
        }
        self.diff(&DiffTarget::Worktree {
            path: change.path().clone(),
            kind: change.kind().into(),
        })
    }

    /// Reads and parses a bounded patch for a worktree or commit target.
    ///
    /// Text standard output that crosses 8 MiB becomes
    /// [`DiffDocument::Truncated`] so a useful prefix remains visible. Truncated
    /// standard error and unsuccessful commands remain failures.
    ///
    /// # Errors
    ///
    /// Returns an error when the runner or Git fails, or when diagnostic output
    /// is incomplete. Exit status 1 is accepted only for the expected
    /// `--no-index` difference produced for an untracked path.
    pub fn diff(&self, target: &DiffTarget) -> Result<DiffDocument, GitError> {
        let command = match target {
            DiffTarget::Worktree {
                path,
                kind: WorktreeDiffKind::Untracked,
            } => GitCommand::UntrackedDiff { path: path.clone() },
            DiffTarget::Worktree { path, .. } => GitCommand::WorktreeDiff { path: path.clone() },
            DiffTarget::Commit {
                commit,
                baseline,
                path,
            } => GitCommand::CommitDiff {
                commit: commit.clone(),
                baseline: baseline.clone(),
                path: path.clone(),
            },
        };
        self.read_patch(command)
    }

    fn read_patch(&self, command: GitCommand) -> Result<DiffDocument, GitError> {
        let output = self.runner.run(Some(&self.root), &command)?;
        if output.stderr_truncated() {
            return Err(GitError::OutputLimit {
                operation: command.kind(),
            });
        }
        let allowed_no_index_difference = matches!(command, GitCommand::UntrackedDiff { .. })
            && output.code() == Some(DIFF_DIFFERENCES_EXIT_CODE)
            && output.stderr().is_empty();
        if !output.success() && !allowed_no_index_difference && !output.stdout_truncated() {
            return Err(command_failed(&output, command.kind()));
        }
        Ok(parse_patch(
            output.stdout(),
            OutputCompleteness::from_truncated(output.stdout_truncated()),
        ))
    }

    /// Reads the direct children of one commit or tree object.
    ///
    /// Recursion is deliberately left to the application so directories can be
    /// expanded lazily.
    ///
    /// # Errors
    ///
    /// Returns an error when Git execution fails, output is incomplete, or an
    /// `ls-tree` record is malformed.
    pub fn tree_entries(&self, treeish: &ObjectId) -> Result<Vec<TreeEntry>, GitError> {
        let output = self.runner.run(
            Some(&self.root),
            &GitCommand::TreeEntries {
                treeish: treeish.clone(),
            },
        )?;
        ensure_complete(&output, "read tree entries")?;
        ensure_success(&output, "read tree entries")?;
        parse_tree_entries(output.stdout())
    }
}

fn decode_file_document(
    bytes: &[u8],
    completeness: OutputCompleteness,
    path: &RepoPath,
    retention: SourceRetention,
) -> FileDocument {
    if bytes.contains(&0) {
        return FileDocument::Binary {
            truncated: completeness.is_truncated(),
            summary: format!("Binary file: {}", path.display()),
        };
    }
    let text = bytes.to_str_lossy();
    let text = if completeness.is_truncated() {
        TextFileDocument::truncated(text.lines().map(ToOwned::to_owned).collect())
    } else if retention.retains_exact_source() && matches!(&text, std::borrow::Cow::Borrowed(_)) {
        TextFileDocument::exact(text.into_owned())
    } else {
        TextFileDocument::display_only(text.lines().map(ToOwned::to_owned).collect())
    };
    FileDocument::Text(text)
}

fn ensure_success(output: &CommandOutput, operation: &'static str) -> Result<(), GitError> {
    if output.success() {
        Ok(())
    } else {
        Err(command_failed(output, operation))
    }
}

fn ensure_complete(output: &CommandOutput, operation: &'static str) -> Result<(), GitError> {
    if output.stdout_truncated() || output.stderr_truncated() {
        Err(GitError::OutputLimit { operation })
    } else {
        Ok(())
    }
}

fn command_failed(output: &CommandOutput, operation: &'static str) -> GitError {
    GitError::CommandFailed {
        operation,
        code: output.code(),
        stderr: output.stderr().to_str_lossy().into_owned(),
    }
}

fn trim_newline(mut value: &[u8]) -> &[u8] {
    while value
        .last()
        .is_some_and(|byte| matches!(byte, b'\n' | b'\r'))
    {
        value = &value[..value.len() - 1];
    }
    value
}

#[cfg(feature = "branch-switch")]
impl<R: GitRunner> GitService<R> {
    /// Switches HEAD, index, and worktree to a listed local branch.
    ///
    /// Git preserves compatible local changes and refuses conflicts. This never
    /// forces a checkout, creates a branch, runs hooks, or recurses into submodules.
    ///
    /// # Errors
    /// Returns Git's error for conflicting changes, missing branches, branches
    /// checked out elsewhere, or process failure. Reload repository state after
    /// a timeout because the process may have changed files before it stopped.
    pub fn switch_branch(&self, branch: &LocalBranch) -> Result<(), GitError> {
        let output = self.runner.run(
            Some(&self.root),
            &GitCommand::SwitchBranch {
                branch: branch.clone(),
            },
        )?;
        ensure_success(&output, "switch branch")?;
        ensure_complete(&output, "switch branch")
    }
}
