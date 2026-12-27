//! The substitutable subprocess boundary and its bounded system implementation.

use std::error::Error;
use std::ffi::OsString;
use std::fmt::{self, Display, Formatter};
use std::io::{self, Read};
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use super::worktree::{CurrentFile, open_current_file, open_root};
use crate::domain::{CommitBaseline, RepositoryRoot};
use crate::git::{GitCommand, OutputCompleteness};

#[cfg(windows)]
mod windows_search;

const MAX_STDOUT_BYTES: usize = 8 * 1024 * 1024;
const MAX_STDERR_BYTES: usize = 64 * 1024;
const MAX_COMMAND_DURATION: Duration = Duration::from_secs(30);
const CHILD_POLL_INTERVAL: Duration = Duration::from_millis(2);
const INITIAL_CAPTURE_CAPACITY: usize = 64 * 1024;
const READ_BUFFER_BYTES: usize = 16 * 1024;
type ReaderResult = io::Result<CommandStream>;
type ReaderHandle = thread::JoinHandle<ReaderResult>;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CommandStatus {
    Succeeded(Option<i32>),
    Failed(Option<i32>),
}

impl CommandStatus {
    const fn from_parts(success: bool, code: Option<i32>) -> Self {
        if success {
            Self::Succeeded(code)
        } else {
            Self::Failed(code)
        }
    }

    const fn succeeded(self) -> bool {
        matches!(self, Self::Succeeded(_))
    }

    const fn code(self) -> Option<i32> {
        match self {
            Self::Succeeded(code) | Self::Failed(code) => code,
        }
    }
}

impl From<ExitStatus> for CommandStatus {
    fn from(status: ExitStatus) -> Self {
        Self::from_parts(status.success(), status.code())
    }
}

/// Bytes retained from a subprocess stream, together with their completeness.
///
/// Custom [`GitRunner`] implementations must report a truncated capture even
/// when the process itself completed successfully. Services reject incomplete
/// structured records and preserve the truncation state for display documents.
#[derive(Clone, Debug)]
pub enum CommandStream {
    /// All bytes produced by the stream.
    Complete(Vec<u8>),
    /// A prefix of the stream, retained up to the runner's capture limit.
    Truncated(Vec<u8>),
}

impl CommandStream {
    /// Returns the retained bytes without decoding them.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        match self {
            Self::Complete(bytes) | Self::Truncated(bytes) => bytes,
        }
    }

    /// Reports whether the retained bytes omit a suffix of the stream.
    #[must_use]
    pub const fn is_truncated(&self) -> bool {
        matches!(self, Self::Truncated(_))
    }
}

/// Captured status and bounded byte streams from one Git invocation.
///
/// Output is kept as bytes so machine-oriented parsers can preserve non-UTF-8
/// repository paths. Typed completeness states distinguish a complete stream
/// from a prefix retained up to the runner limit.
#[derive(Debug)]
pub struct CommandOutput {
    status: CommandStatus,
    stdout: CommandStream,
    stderr: CommandStream,
}

impl CommandOutput {
    /// Creates output for a [`GitRunner`] implementation.
    ///
    /// Preserve the process status independently of each stream's capture
    /// limit; a successful process may still have produced truncated output.
    #[must_use]
    pub fn new(status: ExitStatus, stdout: CommandStream, stderr: CommandStream) -> Self {
        Self {
            status: status.into(),
            stdout,
            stderr,
        }
    }

    /// Reports whether Git returned a successful exit status.
    #[must_use]
    pub const fn success(&self) -> bool {
        self.status.succeeded()
    }

    /// Returns the numeric exit code, or `None` when the process ended by signal.
    #[must_use]
    pub const fn code(&self) -> Option<i32> {
        self.status.code()
    }

    /// Returns captured standard-output bytes.
    #[must_use]
    pub fn stdout(&self) -> &[u8] {
        self.stdout.as_bytes()
    }

    /// Returns captured standard-error bytes.
    #[must_use]
    pub fn stderr(&self) -> &[u8] {
        self.stderr.as_bytes()
    }

    /// Reports whether standard output crossed its configured byte limit.
    #[must_use]
    pub const fn stdout_truncated(&self) -> bool {
        self.stdout.is_truncated()
    }

    /// Reports whether standard error crossed its configured byte limit.
    #[must_use]
    pub const fn stderr_truncated(&self) -> bool {
        self.stderr.is_truncated()
    }
}

/// A failure at the repository discovery, subprocess, or parsing boundary.
#[non_exhaustive]
#[derive(Debug)]
pub enum GitError {
    /// The operating system prevented a process or filesystem operation.
    Io {
        /// Stable human-readable operation context.
        operation: &'static str,
        /// Underlying operating-system error.
        source: io::Error,
    },
    /// Git completed with an unsuccessful exit status.
    CommandFailed {
        /// Stable human-readable operation context.
        operation: &'static str,
        /// Numeric exit code, absent when the process ended by signal.
        code: Option<i32>,
        /// Bounded, lossy-decoded standard-error text.
        stderr: String,
    },
    /// Structured output exceeded its safe capture limit.
    OutputLimit {
        /// Stable human-readable operation context.
        operation: &'static str,
    },
    /// Git did not complete within the runner's duration limit.
    TimedOut {
        /// Stable human-readable operation context.
        operation: &'static str,
    },
    /// Complete machine output did not satisfy the expected grammar.
    Parse {
        /// Name of the data format being decoded.
        context: &'static str,
        /// Specific malformed-record detail.
        detail: String,
    },
    /// Repository or platform state falls outside `ChronoGit`'s support boundary.
    Unsupported(String),
}

impl GitError {
    /// Constructs a machine-output parsing error with stable context.
    #[must_use]
    pub fn parse(context: &'static str, detail: impl Into<String>) -> Self {
        Self::Parse {
            context,
            detail: detail.into(),
        }
    }
}

impl Display for GitError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { operation, .. } => write!(formatter, "could not {operation}"),
            Self::CommandFailed {
                operation,
                code,
                stderr,
            } => {
                write!(formatter, "could not {operation} (exit {code:?})")?;
                if !stderr.trim().is_empty() {
                    write!(formatter, ": {}", stderr.trim())?;
                }
                Ok(())
            }
            Self::OutputLimit { operation } => {
                write!(formatter, "{operation} exceeded the output limit")
            }
            Self::TimedOut { operation } => {
                write!(
                    formatter,
                    "{operation} exceeded the {} second time limit",
                    MAX_COMMAND_DURATION.as_secs()
                )
            }
            Self::Parse { context, detail } => {
                write!(formatter, "could not parse {context}: {detail}")
            }
            Self::Unsupported(detail) => formatter.write_str(detail),
        }
    }
}

impl Error for GitError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::CommandFailed { .. }
            | Self::OutputLimit { .. }
            | Self::TimedOut { .. }
            | Self::Parse { .. }
            | Self::Unsupported(_) => None,
        }
    }
}

/// Executes typed [`GitCommand`] values for a [`crate::git::GitService`].
///
/// The trait is the application's deliberate test and substitution boundary for
/// slow, stateful subprocess I/O. Implementations must preserve each command
/// contract and never concatenate repository paths or branch names into shell text.
pub trait GitRunner: Send + Sync + 'static {
    /// Executes one command, optionally within a discovered repository root.
    ///
    /// `root` is `None` during discovery and present for repository-local operations.
    /// A successful `Result` preserves Git's exit status in [`CommandOutput`];
    /// service methods decide which non-zero statuses have domain meaning.
    ///
    /// # Errors
    ///
    /// Returns [`GitError`] when the command cannot be prepared, spawned,
    /// bounded, read, or waited for by the implementation.
    fn run(
        &self,
        root: Option<&RepositoryRoot>,
        command: &GitCommand,
    ) -> Result<CommandOutput, GitError>;
}

/// Production runner that invokes `git` directly without a shell.
/// On Windows, Git starts with `CREATE_NO_WINDOW` for use in GUI applications.
///
/// Standard output is limited to 8 MiB, standard error to 64 KiB, and duration
/// to 30 seconds. Optional locks, prompts, pager, color, external diff, textconv,
/// and fsmonitor execution are disabled for every command.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemGitRunner;

impl GitRunner for SystemGitRunner {
    fn run(
        &self,
        root: Option<&RepositoryRoot>,
        command: &GitCommand,
    ) -> Result<CommandOutput, GitError> {
        #[cfg(windows)]
        if let GitCommand::Grep { query } = command {
            return windows_search::search(required_root(root)?, query);
        }
        let process = build_process(ExecutionRoot::Host(root), command);
        Self::run_process(root, command, process)
    }
}

impl SystemGitRunner {
    /// Runs a typed Git command through a trusted launcher with the same
    /// output and time limits as [`GitRunner::run`].
    ///
    /// `root` is the host worktree used for checked file handles. Git receives
    /// `guest_root` as its `-C` argument. For [`GitCommand::Discover`], pass
    /// `None` and the guest equivalent of `start`. The caller must verify this
    /// mapping and translate the returned top level back to a host path before
    /// returning it to [`crate::git::ReadOnlyRepository::discover`].
    ///
    /// `wrap` receives the prepared Git [`Command`] before spawning. Core trusts
    /// it to forward the arguments individually without a shell and preserve
    /// the environment settings for guest Git. The caller configures any
    /// replacement command, including `CREATE_NO_WINDOW` on Windows, and
    /// selects the guest and user. The runner pipes both output streams and
    /// supplies a checked host file as stdin for untracked diffs.
    /// [`GitCommand::Grep`] uses guest `git grep` even on a Windows host.
    ///
    /// # Errors
    ///
    /// Propagates errors from `wrap` unchanged. Execution can fail for the
    /// same reasons as [`GitRunner::run`].
    pub fn run_through(
        root: Option<&RepositoryRoot>,
        command: &GitCommand,
        guest_root: &Path,
        wrap: impl FnOnce(Command) -> Result<Command, GitError>,
    ) -> Result<CommandOutput, GitError> {
        let process = wrap(build_process(ExecutionRoot::Guest(guest_root), command))?;
        Self::run_process(root, command, process)
    }

    fn run_process(
        root: Option<&RepositoryRoot>,
        command: &GitCommand,
        mut process: Command,
    ) -> Result<CommandOutput, GitError> {
        // --no-index accepts arbitrary filesystem paths, including directories
        // and links. Supply the already checked file as stdin instead.
        if let GitCommand::UntrackedDiff { path } = command {
            let directory = open_root(required_root(root)?.as_path())?;
            let CurrentFile::Regular { file, .. } = open_current_file(&directory, path)? else {
                return Err(GitError::Unsupported(format!(
                    "Not a regular untracked file: {path}"
                )));
            };
            process.stdin(Stdio::from(file));
        }
        #[cfg(windows)]
        let _guard = if let GitCommand::WorktreeDiff { path } = command {
            let directory = open_root(required_root(root)?.as_path())?;
            match open_current_file(&directory, path)? {
                CurrentFile::Unavailable { summary } => return Err(GitError::Unsupported(summary)),
                // Keep the non-delete-sharing handle alive while Git reads by name.
                CurrentFile::Regular { file, .. } => Some(file),
                CurrentFile::Missing => None,
            }
        } else {
            None
        };
        process.stdout(Stdio::piped()).stderr(Stdio::piped());

        let mut child = process.spawn().map_err(|source| GitError::Io {
            operation: command.kind(),
            source,
        })?;
        let stdout = child.stdout.take().ok_or_else(|| GitError::Io {
            operation: command.kind(),
            source: io::Error::other("Git stdout pipe was unavailable"),
        })?;
        let stderr = child.stderr.take().ok_or_else(|| GitError::Io {
            operation: command.kind(),
            source: io::Error::other("Git stderr pipe was unavailable"),
        })?;

        let exceeded = Arc::new(AtomicBool::new(false));
        let stdout_exceeded = Arc::clone(&exceeded);
        let stderr_exceeded = Arc::clone(&exceeded);
        let stdout_reader = match spawn_reader(
            "chronogit-git-stdout",
            stdout,
            MAX_STDOUT_BYTES,
            stdout_exceeded,
        ) {
            Ok(reader) => reader,
            Err(source) => {
                stop_child(&mut child);
                return Err(GitError::Io {
                    operation: command.kind(),
                    source,
                });
            }
        };
        let stderr_reader = match spawn_reader(
            "chronogit-git-stderr",
            stderr,
            MAX_STDERR_BYTES,
            stderr_exceeded,
        ) {
            Ok(reader) => reader,
            Err(source) => {
                stop_child(&mut child);
                let _ignored = stdout_reader.join();
                return Err(GitError::Io {
                    operation: command.kind(),
                    source,
                });
            }
        };

        let status = wait_with_limit(&mut child, &exceeded, command.kind(), MAX_COMMAND_DURATION);
        let stdout = join_reader(stdout_reader, command.kind())?;
        let stderr = join_reader(stderr_reader, command.kind())?;
        let stdout = if let GitCommand::UntrackedDiff { path } = command {
            label_untracked_patch(stdout, path)
        } else {
            stdout
        };
        Ok(CommandOutput::new(status?, stdout, stderr))
    }
}

// Git calls stdin "-" in file headers. Restore the display name without
// modifying hunk contents or growing the bounded output beyond the limit.
fn label_untracked_patch(stdout: CommandStream, path: &crate::domain::RepoPath) -> CommandStream {
    let name = path.display();
    let name = name.escape_debug();
    let mut patch = Vec::with_capacity(stdout.as_bytes().len());
    let mut rest = stdout.as_bytes();
    while let Some(end) = rest.iter().position(|&b| b == b'\n') {
        let (line, tail) = rest.split_at(end + 1);
        if line.starts_with(b"@@") {
            break;
        }
        match line {
            b"diff --git a/- b/-\n" => {
                patch.extend_from_slice(format!("diff --git a/{name} b/{name}\n").as_bytes())
            }
            b"+++ b/-\n" => patch.extend_from_slice(format!("+++ b/{name}\n").as_bytes()),
            b"Binary files /dev/null and b/- differ\n" => patch.extend_from_slice(
                format!("Binary files /dev/null and b/{name} differ\n").as_bytes(),
            ),
            _ => patch.extend_from_slice(line),
        }
        rest = tail;
    }
    patch.extend_from_slice(rest);
    if stdout.is_truncated() || patch.len() > MAX_STDOUT_BYTES {
        patch.truncate(MAX_STDOUT_BYTES);
        CommandStream::Truncated(patch)
    } else {
        CommandStream::Complete(patch)
    }
}

fn required_root(root: Option<&RepositoryRoot>) -> Result<&RepositoryRoot, GitError> {
    root.ok_or_else(|| GitError::Unsupported("missing worktree root".into()))
}

enum ExecutionRoot<'a> {
    Host(Option<&'a RepositoryRoot>),
    Guest(&'a Path),
}

fn build_process(root: ExecutionRoot<'_>, command: &GitCommand) -> Command {
    let mut process = Command::new("git");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

        process.creation_flags(CREATE_NO_WINDOW);
    }
    process
        .stdin(Stdio::null())
        .arg("--no-pager")
        .arg("--literal-pathspecs")
        .arg("-c")
        .arg("color.ui=false")
        .arg("-c")
        .arg("core.quotePath=false")
        .arg("-c")
        .arg("core.fsmonitor=false")
        .arg("-c")
        .arg("log.showSignature=false")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("LC_ALL", "C")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_PAGER", "cat")
        .env("PAGER", "cat");

    match root {
        ExecutionRoot::Host(root) => {
            if let Some(root) = root {
                process.arg("-C").arg(root.as_path());
            }
            if let GitCommand::Discover { start } = command {
                process.arg("-C").arg(start);
            }
        }
        ExecutionRoot::Guest(path) => {
            process.arg("-C").arg(path);
        }
    }

    match command {
        GitCommand::LocalBranches => {
            process.args([
                "for-each-ref",
                "--sort=refname",
                "--format=%(HEAD)%00%(refname)",
                "refs/heads/",
            ]);
        }
        #[cfg(feature = "branch-switch")]
        GitCommand::SwitchBranch { branch } => {
            process
                .args([
                    "-c",
                    "core.hooksPath=/dev/null",
                    "switch",
                    "--no-guess",
                    "--no-recurse-submodules",
                    "--",
                ])
                .arg(branch.as_os_str());
        }
        GitCommand::Discover { .. } => {
            process.args(["rev-parse", "--show-toplevel"]);
        }
        GitCommand::IsBare => {
            process.args(["rev-parse", "--is-bare-repository"]);
        }
        GitCommand::HasHead => {
            process.args(["rev-parse", "--verify", "--quiet", "HEAD"]);
        }
        GitCommand::Status | GitCommand::RepositoryStatus => {
            process.args(["status", "--porcelain=v2", "-z", "--untracked-files=all"]);
            if matches!(command, GitCommand::RepositoryStatus) {
                process.args(["--branch", "--no-ahead-behind"]);
            }
        }
        GitCommand::StagedDiff {
            path,
            original_path,
        } => {
            process.args([
                "diff",
                "--cached",
                "--no-ext-diff",
                "--no-textconv",
                "--find-renames",
                "--find-copies",
                "--",
            ]);
            if let Some(original) = original_path {
                process.arg(original.to_os_string());
            }
            process.arg(path.to_os_string());
        }
        GitCommand::WorktreeDiff { path } => {
            process.args([
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--find-renames",
                "--find-copies",
                "--",
            ]);
            process.arg(path.to_os_string());
        }
        GitCommand::UntrackedDiff { .. } => {
            process.args([
                "diff",
                "--no-index",
                "--src-prefix=a/",
                "--dst-prefix=b/",
                "--no-ext-diff",
                "--no-textconv",
                "--",
                "/dev/null",
                "-",
            ]);
        }
        GitCommand::Commits { page } => {
            process
                .arg("log")
                .arg("-z")
                .arg("--date=iso-strict")
                .arg("--topo-order")
                .arg("--format=%H%x00%P%x00%an%x00%aI%x00%s")
                .arg(format!("--skip={}", page.skip()))
                .arg(format!("--max-count={}", page.limit()));
        }
        GitCommand::RepositoryFiles => {
            process.args([
                "ls-files",
                "-z",
                "--cached",
                "--deduplicate",
                "--others",
                "--exclude-standard",
                "--",
            ]);
        }
        GitCommand::Grep { query } => {
            process.args([
                "grep",
                "--untracked",
                "--no-textconv",
                "--exclude-standard",
                "-z",
                "-n",
                "-I",
                "-F",
                "-e",
            ]);
            process.arg(query).arg("--");
        }
        GitCommand::FileHistory { path, limit } => {
            process
                .arg("log")
                .arg("-z")
                .arg("--date=iso-strict")
                .arg("--format=%H%x00%P%x00%an%x00%aI%x00%s")
                .arg(format!("--max-count={limit}"))
                .arg("--")
                .arg(path.to_os_string());
        }
        GitCommand::RevisionFile { revision, path } => {
            let mut object = OsString::from(revision.as_str());
            object.push(":");
            object.push(path.to_os_string());
            process.args(["cat-file", "blob"]).arg(object);
        }
        GitCommand::RevisionEntry { revision, path } => {
            process
                .args(["ls-tree", "-z", revision.as_str(), "--"])
                .arg(path.to_os_string());
        }
        GitCommand::CommitMessage { commit } => {
            process.args(["show", "-s", "--format=%B", commit.as_str()]);
        }
        GitCommand::ChangedFiles { commit, baseline } => match baseline {
            CommitBaseline::EmptyTree => {
                process.args([
                    "diff-tree",
                    "--root",
                    "--no-commit-id",
                    "--no-ext-diff",
                    "--no-textconv",
                    "--name-status",
                    "-r",
                    "-z",
                    "--find-renames",
                    "--find-copies",
                    commit.as_str(),
                    "--",
                ]);
            }
            CommitBaseline::FirstParent(parent) => {
                process.args([
                    "diff",
                    "--no-ext-diff",
                    "--no-textconv",
                    "--name-status",
                    "-z",
                    "--find-renames",
                    "--find-copies",
                    parent.as_str(),
                    commit.as_str(),
                    "--",
                ]);
            }
        },
        GitCommand::CommitDiff {
            commit,
            baseline,
            path,
        } => {
            match baseline {
                CommitBaseline::EmptyTree => {
                    process.args([
                        "show",
                        "--format=",
                        "--no-ext-diff",
                        "--no-textconv",
                        "--find-renames",
                        "--find-copies",
                        commit.as_str(),
                        "--",
                    ]);
                }
                CommitBaseline::FirstParent(parent) => {
                    process.args([
                        "diff",
                        "--no-ext-diff",
                        "--no-textconv",
                        "--find-renames",
                        "--find-copies",
                        parent.as_str(),
                        commit.as_str(),
                        "--",
                    ]);
                }
            }
            process.arg(path.to_os_string());
        }
        GitCommand::TreeEntries { treeish } => {
            process.args(["ls-tree", "-z", treeish.as_str()]);
        }
    }
    process
}

fn read_limited<R: Read>(mut reader: R, limit: usize, exceeded: &AtomicBool) -> ReaderResult {
    let mut stored = Vec::with_capacity(limit.min(INITIAL_CAPTURE_CAPACITY));
    let mut buffer = [0_u8; READ_BUFFER_BYTES];
    let mut completeness = OutputCompleteness::Complete;
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        let remaining = limit.saturating_sub(stored.len());
        let keep = remaining.min(read);
        stored.extend_from_slice(&buffer[..keep]);
        if keep < read {
            completeness = OutputCompleteness::Truncated;
            exceeded.store(true, Ordering::Release);
        }
    }
    Ok(match completeness {
        OutputCompleteness::Complete => CommandStream::Complete(stored),
        OutputCompleteness::Truncated => CommandStream::Truncated(stored),
    })
}

fn spawn_reader<R: Read + Send + 'static>(
    name: &'static str,
    reader: R,
    limit: usize,
    exceeded: Arc<AtomicBool>,
) -> io::Result<ReaderHandle> {
    thread::Builder::new()
        .name(name.to_owned())
        .spawn(move || read_limited(reader, limit, &exceeded))
}

fn stop_child(child: &mut std::process::Child) {
    let _ignored = child.kill();
    let _ignored = child.wait();
}

fn wait_with_limit(
    child: &mut std::process::Child,
    exceeded: &AtomicBool,
    operation: &'static str,
    timeout: Duration,
) -> Result<ExitStatus, GitError> {
    let started = Instant::now();
    loop {
        if exceeded.load(Ordering::Acquire) {
            let _ignored = child.kill();
            return child
                .wait()
                .map_err(|source| GitError::Io { operation, source });
        }
        if started.elapsed() >= timeout {
            let _ignored = child.kill();
            child
                .wait()
                .map_err(|source| GitError::Io { operation, source })?;
            return Err(GitError::TimedOut { operation });
        }
        if let Some(status) = child
            .try_wait()
            .map_err(|source| GitError::Io { operation, source })?
        {
            return Ok(status);
        }
        thread::sleep(CHILD_POLL_INTERVAL);
    }
}

fn join_reader(handle: ReaderHandle, operation: &'static str) -> Result<CommandStream, GitError> {
    handle
        .join()
        .map_err(|_| GitError::Io {
            operation,
            source: io::Error::other("Git output reader panicked"),
        })?
        .map_err(|source| GitError::Io { operation, source })
}

#[cfg(test)]
mod tests {
    use std::process::{Command, Stdio};
    use std::sync::atomic::AtomicBool;
    use std::time::Duration;

    use super::{GitError, wait_with_limit};

    #[test]
    fn wait_with_limit_terminates_a_slow_child() {
        // Keep stdin open so the fixture blocks on both Windows and Unix.
        // Without -w, hash-object never writes an object.
        let mut child = Command::new("git")
            .args(["hash-object", "--stdin"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap_or_else(|error| panic!("failed to start timeout fixture: {error}"));
        let exceeded = AtomicBool::new(false);

        let result = wait_with_limit(
            &mut child,
            &exceeded,
            "run timeout fixture",
            Duration::from_millis(10),
        );

        assert!(matches!(result, Err(GitError::TimedOut { .. })));
    }
}
