//! Git for Windows can traverse directory junctions while grepping untracked
//! paths. Use Git for ignore rules and open each candidate through the same
//! checked handle boundary as the viewer. Preserve the grep -z -n wire format.

use std::io::{BufRead, BufReader, Read};
use std::process::ExitStatus;
use std::time::Instant;

use super::{
    CommandOutput, CommandStream, GitCommand, GitError, GitRunner, MAX_COMMAND_DURATION,
    MAX_STDOUT_BYTES, RepositoryRoot, SystemGitRunner,
};
use crate::git::parse::parse_file_paths;
use crate::git::worktree::{CurrentFile, open_current_file, open_root};

pub(super) fn search(root: &RepositoryRoot, query: &str) -> Result<CommandOutput, GitError> {
    let operation = "search repository content";
    let started = Instant::now();
    let listing = SystemGitRunner.run(Some(root), &GitCommand::RepositoryFiles)?;
    if !listing.success() || listing.stdout_truncated() || listing.stderr_truncated() {
        return Ok(listing);
    }
    let directory = open_root(root.as_path())?;
    let mut output = Vec::new();
    let mut line = Vec::new();
    for path in parse_file_paths(listing.stdout())? {
        if started.elapsed() >= MAX_COMMAND_DURATION {
            return Err(GitError::TimedOut { operation });
        }
        let CurrentFile::Regular { file, .. } = open_current_file(&directory, &path)? else {
            continue;
        };
        let mut reader = BufReader::new(file);
        let start = output.len();
        for number in 1..=u32::MAX {
            line.clear();
            let count = reader
                .by_ref()
                .take(MAX_STDOUT_BYTES as u64 + 1)
                .read_until(b'\n', &mut line)
                .map_err(|source| GitError::Io { operation, source })?;
            if count == 0 {
                break;
            }
            if started.elapsed() >= MAX_COMMAND_DURATION {
                return Err(GitError::TimedOut { operation });
            }
            if line.contains(&0) {
                output.truncate(start);
                break;
            }
            if count > MAX_STDOUT_BYTES {
                return Err(GitError::OutputLimit { operation });
            }
            // A UTF-8 query can only match inside a valid run of the original bytes.
            if line
                .utf8_chunks()
                .any(|chunk| chunk.valid().contains(query))
            {
                let number = number.to_string();
                let content = line.strip_suffix(b"\n").unwrap_or(&line);
                if output.len() + path.as_bytes().len() + number.len() + content.len() + 3
                    > MAX_STDOUT_BYTES
                {
                    return Err(GitError::OutputLimit { operation });
                }
                output.extend_from_slice(path.as_bytes());
                output.push(0);
                output.extend_from_slice(number.as_bytes());
                output.push(0);
                output.extend_from_slice(content);
                output.push(b'\n');
            }
        }
    }
    Ok(CommandOutput::new(
        ExitStatus::default(),
        CommandStream::Complete(output),
        CommandStream::Complete(Vec::new()),
    ))
}
