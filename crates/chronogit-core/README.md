# chronogit-core

Browse a non-bare Git worktree from a Rust application using Rust 1.88 or
newer. The default runner uses Git on `PATH`. On native Windows it starts
Git for Windows with `CREATE_NO_WINDOW` to avoid flashing a console in GUI
applications. The TUI, command line and language servers live in the separate
`chronogit` package.

## Use from a checkout

Adjust the path relative to your application's manifest.

```toml
[dependencies]
chronogit-core = { path = "../chronogit/crates/chronogit-core" }
```

```rust
use chronogit_core::git::{GitError, ReadOnlyRepository, SystemGitRunner};
use std::path::Path;

fn browse(start: &Path) -> Result<(), GitError> {
    let repo = ReadOnlyRepository::discover(SystemGitRunner, start)?;
    let status = repo.status()?;
    println!("{}  {:?}  dirty={}", repo.root(), status.head, status.is_dirty());
    for change in &status.changes {
        let diff = repo.change_diff(change)?;
        println!("{:?} {} ({} rows)", change.area(), change.path(), diff.lines().len());
    }
    Ok(())
}
```

The separate client in the source repository has its own Cargo workspace
and depends only on this package. Run it from the checkout root with
`cargo run --locked --manifest-path examples/core-client/Cargo.toml -- .`.
Calls block. Run them on a bounded background worker and discard stale
responses when the active selection changes. Each call observes the repository
at the time of the call. A status row does not freeze the index or disk.

## Browsing operations

| Need | Public API |
| --- | --- |
| Discover from a subdirectory | `discover` and `root`. `status()` reads HEAD and both status columns together. Match `Head::Unborn`, `Branch` or `Detached`. |
| Code | `repository_files` lists cached and non-ignored untracked paths. `search_files` uses smart case. `search_content` finds literal text with one-based line numbers. |
| Text | `file_content` reads the worktree. `source_file` accepts `FileRevision::WorkingTree` or `Commit(ObjectId)`. |
| Changes | `status()?.changes` contains a row for each changed side. Use both `area()` and `path()` as a row key. `kind()` describes additions, edits, deletions, renames and conflicts. |
| Patches | `change_diff` compares HEAD to index (empty tree before the first commit), index to disk, or an empty file to untracked contents. `diff(DiffTarget::Commit)` compares a commit with its baseline. Each `DiffLine` has a kind, optional old/new numbers and display text including the patch marker. |
| History | `commits(CommitPage::new(skip, limit))`, `commit_message`, `changed_files`, `file_history` and `tree_entries`. Use a nonzero limit, full object IDs and `CommitSummary::baseline()` for the first parent or empty tree. Expand directories by tree object ID. File history filters the selected path without following renames. |

`FileDocument::Text` provides display lines. `numbered_lines()` starts at
one. `is_empty()` identifies a complete zero-byte file. `source()` preserves
line endings and the final newline only for complete, retained UTF-8.
Lossy display text, truncated prefixes, links, unavailable and binary data
have no authoritative source. Check `is_truncated()` on both file and patch
documents. Match `UnavailableReason::Missing` or `NonRegular` for absent
or rejected paths. For filesystem access failures match `GitError::Io`
and inspect `source.kind()`, including `PermissionDenied`. Git subprocess
errors carry an exit code and bounded diagnostic in `GitError::CommandFailed`.
Structured output overflow, parse failures and timeouts are separate errors.

## Run Git through a launcher

A custom `GitRunner` can use `SystemGitRunner::run_through` to run Git in a
guest. Core builds the Git arguments and environment, then calls your trusted
closure once. Return the command Core should spawn.

For example, suppose the host root is `\\wsl.localhost\Ubuntu\home\user\project`.
Pass a trusted `wsl.exe` command with your application's Windows launch
settings, including `CREATE_NO_WINDOW` for a GUI. This example sets the
environment inside Linux and passes each Git argument separately.

```rust,no_run
use chronogit_core::domain::RepositoryRoot;
use chronogit_core::git::{CommandOutput, GitCommand, GitError, SystemGitRunner};
use std::path::Path;
use std::process::{Command, Stdio};

fn wsl_status(host: &RepositoryRoot, mut wsl: Command) -> Result<CommandOutput, GitError> {
    let guest = Path::new("/home/user/project");
    SystemGitRunner::run_through(Some(host), &GitCommand::RepositoryStatus, guest, |git| {
        wsl.stdin(Stdio::null())
            .args(["--distribution", "Ubuntu", "--user", "user", "--cd"])
            .arg(guest)
            .args(["--exec", "/usr/bin/env"]);
        for (name, value) in git.get_envs() {
            if let Some(value) = value {
                let mut entry = name.to_owned();
                entry.push("=");
                entry.push(value);
                wsl.arg(entry);
            }
        }
        wsl.arg("/usr/bin/git").args(git.get_args());
        Ok(wsl)
    })
}
```

- Your runner selects the launcher, distribution and user, and verifies
  that both paths refer to the same worktree. Core uses the host root for
  checked file handles and the guest path for Git's `-C`.
- For `GitCommand::Discover`, pass `None` and the guest path corresponding
  to `start`. Core returns the guest's output unchanged. Before returning
  a successful, complete result to `ReadOnlyRepository::discover`, verify
  the reported top level and map it to an absolute host path.
- A replacement command has its own startup settings. Forward the prepared
  arguments and environment to guest Git without shell interpolation. Core
  captures stdout and stderr, supplies the checked file as stdin for untracked
  diffs and applies the usual limits to the process it spawns. The launcher
  must forward the streams and exit status and manage its child processes.

## Boundaries and limits

- The default build has no branch switch command. `ReadOnlyRepository` keeps
  the same browsing surface even if another dependency enables `branch-switch`.
  The TUI enables it explicitly and uses `GitService::switch_branch`.
- The system runner passes separate arguments to Git, uses literal pathspecs,
  disables optional locks, prompts, paging, fsmonitor, external diff and textconv,
  and requests no lazy fetching. Use trusted Git installations and repositories.
  Git still interprets local configuration and attributes, including filters.
  A custom `GitRunner` must enforce its own process and resource guarantees.
- Per Git process the limits are 30 seconds, 8 MiB stdout and 64 KiB stderr.
  File previews retain at most 8 MiB of input. Structured results reject partial
  captures. A truncated patch retains complete lines only. Line numbers refer
  to ordinary unified hunks. Combined conflict hunks may lack positions.
- Pass `RepoPath` values back to the library. `display()` can be lossy and
  needs escaping for the destination UI. Unix keeps Git bytes. Windows requires
  UTF-8 with forward slashes and rejects backslashes, drive and stream syntax,
  device names and ambiguous components. Unsupported names can fail a listing.
- Worktree file reads walk from a directory handle. Unix uses `openat` and
  previews a final symlink target. Windows uses `windows-sys` to open individual
  components relative to their parent and reject reparse points, including
  junctions. Both read the checked regular-file handle. Untracked diffs supply
  that kind of handle as Git's stdin. Tracked diffs and status still use Git's
  worktree semantics and are not atomic with concurrent edits.
- Native Windows search uses Git's file listing and checks each candidate
  through the worktree reader. It skips NUL-containing files, checks the time
  budget between reads, and rejects a line or aggregate output over 8 MiB.
  Unix and `run_through` use `git grep`. Use single-line literal queries for
  portable results.

## Migrating from ChronoGit 0.10

The application re-exports `chronogit::git` and the shared types under
`chronogit::domain`. Standalone users can change the prefix to
`chronogit_core` and replace `GitService::discover` with
`ReadOnlyRepository::discover`. The compatibility service keeps display-only
text until `enable_exact_source()` is called. Its `changes()` method still
omits staged-only rows. Use `status()` and `change_diff()` for both sides.

Custom runners should handle the new `RepositoryStatus`, `StagedDiff` and
`RevisionEntry` commands. `SwitchBranch` exists only with `branch-switch`.
Matches on `FileDocument::Binary` and `Unavailable` can use `..` to ignore
the new `truncated` and `reason` fields. Code constructing either variant
must supply those fields.
