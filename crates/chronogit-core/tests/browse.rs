//! Public API against real repositories, including Git for Windows.

use std::error::Error;
use std::fs;
use std::num::NonZeroUsize;
use std::path::Path;
use std::process::Command;

use chronogit_core::domain::{
    ChangeArea, ChangeKind, CommitPage, DiffDocument, DiffLineKind, DiffTarget, FileDocument,
    FileRevision, Head, RepoPath, UnavailableReason, WorktreeDiffKind,
};
use chronogit_core::git::{GitCommand, GitRunner, ReadOnlyRepository, SystemGitRunner};
use tempfile::TempDir;

type TestResult = Result<(), Box<dyn Error>>;

struct Fixture(TempDir);

impl Fixture {
    fn new() -> Result<Self, Box<dyn Error>> {
        let repo = Self(tempfile::Builder::new().prefix("日本語 repo ").tempdir()?);
        repo.git(&["init", "-b", "main"]);
        repo.git(&["config", "user.name", "ChronoGit Tests"]);
        repo.git(&["config", "user.email", "test@example.invalid"]);
        repo.git(&["config", "core.autocrlf", "false"]);
        repo.git(&["config", "commit.gpgsign", "false"]);
        Ok(repo)
    }

    fn root(&self) -> &Path {
        self.0.path()
    }

    fn git(&self, args: &[&str]) -> Vec<u8> {
        let output = Command::new("git")
            .arg("-C")
            .arg(self.root())
            .args(args)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .output()
            .unwrap_or_else(|e| panic!("git {args:?}: {e}"));
        assert!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        output.stdout
    }

    fn open(&self) -> Result<ReadOnlyRepository, chronogit_core::git::GitError> {
        ReadOnlyRepository::discover(SystemGitRunner, self.root())
    }
}

fn path(name: &str) -> RepoPath {
    RepoPath::try_from(name.as_bytes()).unwrap_or_else(|e| panic!("path: {e}"))
}

#[test]
fn literal_search_matches_original_bytes_around_invalid_utf8() -> TestResult {
    let repo = Fixture::new()?;
    fs::write(repo.root().join("mixed.txt"), b"left\xffright\n")?;
    let service = repo.open()?;
    let hits = service.search_content("right")?;
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].preview(), "left\u{fffd}right");
    assert!(service.search_content("\u{fffd}")?.is_empty());
    assert!(service.search_content("leftright")?.is_empty());
    Ok(())
}

#[test]
fn unborn_staged_then_detached() -> TestResult {
    let repo = Fixture::new()?;
    let service = repo.open()?;
    let status = service.status()?;
    assert!(matches!(status.head, Head::Unborn(ref b) if b.display() == "main"));
    assert!(!status.is_dirty());
    assert!(
        service
            .commits(CommitPage::new(0, NonZeroUsize::MIN))?
            .is_empty()
    );
    assert!(
        service
            .file_history(&path("-初回.txt"), NonZeroUsize::MIN)?
            .is_empty()
    );
    fs::write(repo.root().join("-初回.txt"), b"first\n")?;
    repo.git(&["add", "--", "-初回.txt"]);
    let staged = service.status()?;
    assert!(staged.is_dirty());
    assert_eq!(staged.changes.len(), 1);
    assert_eq!(staged.changes[0].area(), ChangeArea::Staged);
    assert!(service.changes()?.is_empty());
    let patch = service.change_diff(&staged.changes[0])?;
    assert!(
        patch
            .lines()
            .iter()
            .any(|l| l.text() == "+first" && l.new_line().is_some())
    );
    repo.git(&["commit", "-m", "initial"]);
    repo.git(&["switch", "--detach"]);
    assert!(matches!(service.status()?.head, Head::Detached(_)));
    Ok(())
}

#[test]
fn browses_both_sides_and_history_without_modifying_repository() -> TestResult {
    let repo = Fixture::new()?;
    let root = repo.root();
    let name = "-日本語 space.txt";
    fs::create_dir(root.join("src"))?;
    fs::write(root.join(name), b"base\r\nkept\r\n")?;
    fs::write(root.join("src/old"), b"renamed\n")?;
    fs::write(root.join("gone"), b"gone\n")?;
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-m", "initial", "-m", "body"]);
    repo.git(&["commit", "--allow-empty", "-m", "second"]);
    repo.git(&["mv", "src/old", "src/new"]);
    fs::remove_file(root.join("gone"))?;
    fs::write(root.join(name), b"index\r\nkept\r\n")?;
    repo.git(&["add", "--", name]);
    fs::write(root.join(name), b"work\r\nkept\r\n")?;
    fs::write(root.join("-new file"), b"untracked needle\n")?;

    let snapshot = || -> Result<_, std::io::Error> {
        Ok((
            repo.git(&["rev-parse", "HEAD"]),
            fs::read(root.join(".git/HEAD"))?,
            fs::read(root.join(".git/index"))?,
            fs::read(root.join(name))?,
            fs::read(root.join("src/new"))?,
            fs::read(root.join("-new file"))?,
            root.join("gone").exists(),
            root.join("src/old").exists(),
        ))
    };
    // If either external program is invoked the comparison must fail.
    repo.git(&["config", "diff.external", "chronogit-no-external-diff"]);
    repo.git(&["config", "diff.test.textconv", "chronogit-no-textconv"]);
    fs::write(root.join(".git/info/attributes"), "*.txt diff=test\n")?;
    let before = snapshot()?;
    let service = ReadOnlyRepository::discover(SystemGitRunner, &root.join("src"))?;
    assert_eq!(
        service.root().as_path().canonicalize()?,
        root.canonicalize()?
    );
    let status = service.status()?;
    assert!(matches!(status.head, Head::Branch { ref branch, .. } if branch.display() == "main"));
    assert_eq!(status.changes.len(), 5);
    let file = path(name);
    assert!(service.repository_files()?.contains(&file));
    assert_eq!(service.search_files("日本語")?[0].path(), &file);
    assert_eq!(
        service.search_content("needle")?[0].path(),
        &path("-new file")
    );
    assert_eq!(
        service.search_content("kept")?[0].line().map(|n| n.value()),
        Some(2)
    );
    let text = service.file_content(&file)?;
    assert_eq!(text.source(), Some("work\r\nkept\r\n"));
    assert_eq!(
        text.numbered_lines()
            .map(|(n, t)| (n.value(), t))
            .collect::<Vec<_>>(),
        [(1, "work"), (2, "kept")]
    );
    for (area, removed, added) in [
        (ChangeArea::Staged, "-base", "+index"),
        (ChangeArea::Unstaged, "-index", "+work"),
    ] {
        let change = status
            .changes
            .iter()
            .find(|c| c.path() == &file && c.area() == area)
            .ok_or("missing side")?;
        let patch = service.change_diff(change)?;
        assert!(
            patch
                .lines()
                .iter()
                .any(|l| l.kind() == DiffLineKind::Removed
                    && l.text() == removed
                    && l.old_line().map(|n| n.value()) == Some(1)
                    && l.new_line().is_none())
        );
        assert!(patch.lines().iter().any(|l| l.kind() == DiffLineKind::Added
            && l.text() == added
            && l.new_line().map(|n| n.value()) == Some(1)
            && l.old_line().is_none()));
    }
    for (kind, expected) in [
        (ChangeKind::Deleted, "-gone"),
        (ChangeKind::Renamed, "rename from src/old"),
        (ChangeKind::Untracked, "+untracked needle"),
    ] {
        let change = status
            .changes
            .iter()
            .find(|c| c.kind() == kind)
            .ok_or("missing change")?;
        if kind == ChangeKind::Renamed {
            assert_eq!(change.original_path(), Some(&path("src/old")));
        }
        if kind == ChangeKind::Untracked {
            assert_eq!(change.area(), ChangeArea::Untracked);
        }
        let patch = service.change_diff(change)?;
        if kind == ChangeKind::Untracked {
            assert!(patch.lines().iter().any(|l| l.text() == "+++ b/-new file"));
        }
        assert!(
            patch.lines().iter().any(|l| l.text() == expected),
            "{patch:?}"
        );
    }
    let first = &service.commits(CommitPage::new(1, NonZeroUsize::MIN))?[0];
    assert_eq!(first.subject(), "initial");
    assert!(service.commit_message(first.id())?.body().contains("body"));
    assert_eq!(
        service.file_history(&file, NonZeroUsize::MIN)?[0].id(),
        first.id()
    );
    assert_eq!(
        service.changed_files(first.id(), &first.baseline())?.len(),
        3
    );
    assert!(
        service
            .tree_entries(first.id())?
            .iter()
            .any(|e| e.name() == &file)
    );
    assert!(matches!(
        service.source_file(&FileRevision::Commit(first.id().clone()), &path("src"))?,
        FileDocument::Unavailable {
            reason: UnavailableReason::NonRegular,
            ..
        }
    ));
    let historical = service.source_file(&FileRevision::Commit(first.id().clone()), &file)?;
    assert_eq!(historical.source(), Some("base\r\nkept\r\n"));
    let diff = service.diff(&DiffTarget::Commit {
        commit: first.id().clone(),
        baseline: first.baseline(),
        path: file,
    })?;
    assert!(diff.lines().iter().any(|l| l.text() == "+base"));
    assert_eq!(snapshot()?, before);
    Ok(())
}

#[test]
fn exact_empty_lossy_binary_missing_and_oversized_content() -> TestResult {
    let repo = Fixture::new()?;
    let root = repo.root();
    fs::write(root.join("empty"), b"")?;
    fs::write(root.join("binary"), b"text\0data")?;
    fs::write(root.join("lossy"), b"\xff\n")?;
    let big = vec![b'x'; 8 * 1024 * 1024 + 1];
    fs::write(root.join("large"), big)?;
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-m", "files"]);
    let service = repo.open()?;
    let id = service.commits(CommitPage::new(0, NonZeroUsize::MIN))?[0]
        .id()
        .clone();
    for revision in [FileRevision::WorkingTree, FileRevision::Commit(id)] {
        let read = |name| service.source_file(&revision, &path(name));
        let empty = read("empty")?;
        assert!(empty.is_empty());
        assert_eq!(empty.source(), Some(""));
        assert!(matches!(
            read("missing")?,
            FileDocument::Unavailable {
                reason: UnavailableReason::Missing,
                ..
            }
        ));
        assert!(matches!(read("binary")?, FileDocument::Binary { .. }));
        let lossy = read("lossy")?;
        assert_eq!(lossy.lines(), ["�"]);
        assert!(lossy.source().is_none() && !lossy.is_truncated());
        let large = read("large")?;
        assert!(large.is_truncated() && large.source().is_none());
    }
    fs::write(root.join("binary"), b"x\0x")?;
    assert!(matches!(
        service.change_diff(&service.status()?.changes[0])?,
        DiffDocument::Binary { .. }
    ));
    Ok(())
}

#[test]
fn direct_and_wrapped_git_limit_stdout_to_eight_mib() -> TestResult {
    let repo = Fixture::new()?;
    let limit = 8 * 1024 * 1024;
    fs::write(repo.root().join("large"), vec![b'x'; limit + 1])?;
    repo.git(&["add", "large"]);
    repo.git(&["commit", "-m", "large blob"]);
    let service = repo.open()?;
    let root = Some(service.root());
    let command = GitCommand::RevisionFile {
        revision: service.commits(CommitPage::new(0, NonZeroUsize::MIN))?[0]
            .id()
            .clone(),
        path: path("large"),
    };
    for output in [
        SystemGitRunner.run(root, &command)?,
        SystemGitRunner::run_through(root, &command, repo.root(), Ok)?,
    ] {
        assert!(output.stdout_truncated());
        assert_eq!(output.stdout().len(), limit);
        assert!(!output.stderr_truncated());
    }
    Ok(())
}

#[cfg(windows)]
#[test]
fn native_windows_search_checks_files_while_the_launcher_runs_git_grep() -> TestResult {
    let repo = Fixture::new()?;
    fs::write(repo.root().join("sample"), b"other text\n")?;
    let service = repo.open()?;
    let root = Some(service.root());
    let command = GitCommand::Grep {
        query: "absent".into(),
    };
    // The handle-based search successfully returns an empty list. Git grep
    // communicates the same result with exit code 1.
    let native = SystemGitRunner.run(root, &command)?;
    assert!(native.success() && native.stdout().is_empty());
    let wrapped = SystemGitRunner::run_through(root, &command, repo.root(), Ok)?;
    assert_eq!(wrapped.code(), Some(1));
    assert!(wrapped.stdout().is_empty());
    Ok(())
}

fn check_link(root: &Path) -> TestResult {
    let service = ReadOnlyRepository::discover(SystemGitRunner, root)?;
    let file = path("linked/secret.txt");
    assert!(matches!(
        service.file_content(&file)?,
        FileDocument::Unavailable {
            reason: UnavailableReason::NonRegular,
            ..
        }
    ));
    assert!(
        service
            .diff(&DiffTarget::Worktree {
                path: file,
                kind: WorktreeDiffKind::Untracked
            })
            .is_err()
    );
    assert!(service.search_content("outside-content")?.is_empty());
    Ok(())
}

#[cfg(unix)]
#[test]
fn rejects_directory_symlink_in_reads_diffs_and_search() -> TestResult {
    let repo = Fixture::new()?;
    let outside = tempfile::tempdir()?;
    fs::write(outside.path().join("secret.txt"), b"outside-content")?;
    std::os::unix::fs::symlink(outside.path(), repo.root().join("linked"))?;
    check_link(repo.root())
}

#[cfg(windows)]
#[test]
#[ignore = "requires junction creation permission, run explicitly on Windows CI"]
fn rejects_directory_junction_in_reads_diffs_and_search() -> TestResult {
    let repo = std::env::var_os("CHRONOGIT_JUNCTION_REPO").ok_or("missing CI fixture")?;
    let root = Path::new(&repo);
    fs::read_link(root.join("linked"))?;
    check_link(root)
}

#[test]
fn revision_errors_do_not_look_like_missing_files() -> TestResult {
    let repo = Fixture::new()?;
    let revision = FileRevision::Commit(chronogit_core::domain::ObjectId::parse("f".repeat(40))?);
    assert!(matches!(
        repo.open()?.source_file(&revision, &path("file")),
        Err(chronogit_core::git::GitError::CommandFailed { .. })
    ));
    Ok(())
}

#[test]
fn custom_runner_preserves_limits_and_permission_errors() -> TestResult {
    use chronogit_core::domain::RepositoryRoot;
    use chronogit_core::git::{CommandOutput, CommandStream, GitError};
    use std::io::ErrorKind;

    struct Restricted;
    impl GitRunner for Restricted {
        fn run(
            &self,
            root: Option<&RepositoryRoot>,
            command: &GitCommand,
        ) -> Result<CommandOutput, GitError> {
            match command {
                GitCommand::Discover { .. } | GitCommand::IsBare => {
                    SystemGitRunner.run(root, command)
                }
                GitCommand::RepositoryStatus => Ok(CommandOutput::new(
                    std::process::ExitStatus::default(),
                    CommandStream::Truncated(
                        b"# branch.oid (initial)\0# branch.head main\0".to_vec(),
                    ),
                    CommandStream::Complete(Vec::new()),
                )),
                GitCommand::RepositoryFiles => Err(GitError::Io {
                    operation: command.kind(),
                    source: ErrorKind::PermissionDenied.into(),
                }),
                _ => panic!("unexpected command: {command:?}"),
            }
        }
    }
    let repo = Fixture::new()?;
    let service = ReadOnlyRepository::discover(Restricted, repo.root())?;
    assert!(matches!(
        service.status(),
        Err(GitError::OutputLimit { .. })
    ));
    assert!(
        matches!(service.repository_files(), Err(GitError::Io { source, .. }) if source.kind() == ErrorKind::PermissionDenied)
    );
    Ok(())
}
