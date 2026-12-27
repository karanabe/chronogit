//! Exercise the launcher boundary without requiring a guest installation.

use std::error::Error;
use std::ffi::OsStr;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use chronogit_core::domain::{RepoPath, RepositoryRoot};
use chronogit_core::git::{GitCommand, GitError, SystemGitRunner};

type TestResult = Result<(), Box<dyn Error>>;

#[test]
fn launcher_receives_only_the_guest_directory_and_literal_git_arguments() -> TestResult {
    let dir = tempfile::tempdir()?;
    let host = RepositoryRoot::new(dir.path().to_owned())?;
    let guest = "/home/user/日本語 project";
    let query = "-日本語 text $(echo) 'quoted' & | *";
    let common = [
        "--no-pager",
        "--literal-pathspecs",
        "-c",
        "color.ui=false",
        "-c",
        "core.quotePath=false",
        "-c",
        "core.fsmonitor=false",
        "-c",
        "log.showSignature=false",
        "-C",
        guest,
    ];
    for (root, command, args) in [
        (
            None,
            GitCommand::Discover {
                start: host.as_path().to_owned(),
            },
            &["rev-parse", "--show-toplevel"][..],
        ),
        (
            Some(&host),
            GitCommand::RepositoryStatus,
            &[
                "status",
                "--porcelain=v2",
                "-z",
                "--untracked-files=all",
                "--branch",
                "--no-ahead-behind",
            ],
        ),
        (
            Some(&host),
            GitCommand::Grep {
                query: query.into(),
            },
            &[
                "grep",
                "--untracked",
                "--no-textconv",
                "--exclude-standard",
                "-z",
                "-n",
                "-I",
                "-F",
                "-e",
                query,
                "--",
            ],
        ),
        #[cfg(feature = "branch-switch")]
        (
            Some(&host),
            GitCommand::SwitchBranch {
                branch: chronogit_core::domain::LocalBranch::from_ref(b"refs/heads/topic", false)
                    .ok_or("invalid test branch")?,
            },
            &[
                "-c",
                "core.hooksPath=/dev/null",
                "switch",
                "--no-guess",
                "--no-recurse-submodules",
                "--",
                "topic",
            ],
        ),
    ] {
        let result = SystemGitRunner::run_through(root, &command, Path::new(guest), |git| {
            assert_eq!(git.get_program(), "git");
            let actual: Vec<_> = git.get_args().collect();
            assert_eq!(actual, [common.as_slice(), args].concat());
            assert!(!actual.contains(&host.as_path().as_os_str()));
            for (name, value) in [
                ("GIT_NO_LAZY_FETCH", "1"),
                ("LC_ALL", "C"),
                ("GIT_OPTIONAL_LOCKS", "0"),
                ("GIT_TERMINAL_PROMPT", "0"),
                ("GIT_PAGER", "cat"),
                ("PAGER", "cat"),
            ] {
                assert!(
                    git.get_envs()
                        .any(|(key, v)| key == name && v == Some(OsStr::new(value))),
                    "{name}"
                );
            }
            Err(GitError::Unsupported("launcher unavailable".into()))
        });
        assert!(matches!(result, Err(GitError::Unsupported(msg)) if msg == "launcher unavailable"));
    }
    Ok(())
}

#[test]
fn replacement_receives_the_checked_host_file_for_untracked_diffs() -> TestResult {
    let host_dir = tempfile::tempdir()?;
    let guest_dir = tempfile::tempdir()?;
    let host = RepositoryRoot::new(host_dir.path().to_owned())?;
    let name = "-日本語 $(echo).txt";
    let path = RepoPath::try_from(name.as_bytes())?;
    fs::write(host.as_path().join(name), b"host file\n")?;
    fs::write(guest_dir.path().join(name), b"guest file\n")?;
    let command = GitCommand::UntrackedDiff { path };
    let output = SystemGitRunner::run_through(Some(&host), &command, guest_dir.path(), |git| {
        let mut replacement = Command::new(git.get_program());
        replacement.args(git.get_args());
        for (key, value) in git.get_envs() {
            if let Some(value) = value {
                replacement.env(key, value);
            }
        }
        Ok(replacement)
    })?;
    assert_eq!(output.code(), Some(1));
    let patch = std::str::from_utf8(output.stdout())?;
    assert!(patch.contains(&format!("+++ b/{name}\n")));
    assert!(patch.ends_with("+host file\n"));
    Ok(())
}

#[test]
fn wrapped_diffs_reject_a_host_directory_before_spawning() -> TestResult {
    let dir = tempfile::tempdir()?;
    let host = RepositoryRoot::new(dir.path().to_owned())?;
    fs::create_dir(host.as_path().join("directory"))?;
    let path = RepoPath::try_from("directory".as_bytes())?;
    let check = |command| {
        let result =
            SystemGitRunner::run_through(Some(&host), &command, Path::new("/guest"), |_| {
                Ok(Command::new("chronogit-must-not-launch"))
            });
        assert!(matches!(result, Err(GitError::Unsupported(_))));
    };
    #[cfg(windows)]
    check(GitCommand::WorktreeDiff { path: path.clone() });
    check(GitCommand::UntrackedDiff { path });
    Ok(())
}

#[test]
fn stops_launcher_on_stderr_overflow() -> TestResult {
    // Reuse this test executable as a portable child that would otherwise succeed.
    const CHILD: &str = "CHRONOGIT_STDERR_FIXTURE";
    if std::env::var_os(CHILD).is_some() {
        std::io::stderr().write_all(&vec![b'x'; 64 * 1024 + 1])?;
        std::thread::sleep(Duration::from_secs(5));
        return Ok(());
    }

    let mut launcher = Command::new(std::env::current_exe()?);
    launcher
        .args([
            "--exact",
            "stops_launcher_on_stderr_overflow",
            "--nocapture",
        ])
        .env(CHILD, "1");
    let command = GitCommand::Discover { start: ".".into() };
    let output =
        SystemGitRunner::run_through(None, &command, Path::new("/guest"), |_| Ok(launcher))?;
    assert!(!output.success());
    assert!(output.stderr_truncated());
    assert_eq!(output.stderr().len(), 64 * 1024);
    Ok(())
}
