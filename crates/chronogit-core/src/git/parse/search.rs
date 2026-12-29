//! Parsing NUL-delimited repository file and fixed-text match records.

use crate::domain::{LineNumber, RepoPath, SearchHit};
use crate::git::GitError;

pub(crate) fn parse_file_paths(input: &[u8]) -> Result<Vec<RepoPath>, GitError> {
    input
        .split(|byte| *byte == 0)
        .filter(|field| !field.is_empty())
        .map(|field| {
            RepoPath::from_bytes(field.to_vec())
                .map_err(|detail| GitError::parse("repository file list", detail.to_string()))
        })
        .collect()
}

pub(crate) fn parse_grep_matches(mut input: &[u8]) -> Result<Vec<SearchHit>, GitError> {
    let mut matches = Vec::new();
    while !input.is_empty() {
        let Some(path_end) = input.iter().position(|&byte| byte == 0) else {
            return Err(GitError::parse(
                "content search",
                "result is missing the path separator",
            ));
        };
        let path = RepoPath::from_bytes(input[..path_end].to_vec())
            .map_err(|detail| GitError::parse("content search path", detail.to_string()))?;
        input = &input[path_end + 1..];

        let Some(line_end) = input.iter().position(|&byte| byte == 0) else {
            return Err(GitError::parse(
                "content search",
                "result is missing the line-number separator",
            ));
        };
        let line = std::str::from_utf8(&input[..line_end])
            .map_err(|_| GitError::parse("content search", "line number is not ASCII"))?
            .parse::<u32>()
            .map_err(|_| GitError::parse("content search", "line number is invalid"))?;
        let line = LineNumber::new(line)
            .ok_or_else(|| GitError::parse("content search", "line number must be one-based"))?;
        input = &input[line_end + 1..];

        let preview_end = input
            .iter()
            .position(|&byte| byte == b'\n')
            .unwrap_or(input.len());
        let preview = String::from_utf8_lossy(&input[..preview_end]).into_owned();
        matches.push(SearchHit::content(path, line, preview));
        input = if preview_end == input.len() {
            &[]
        } else {
            &input[preview_end + 1..]
        };
    }
    Ok(matches)
}

#[cfg(test)]
mod tests {
    use super::{parse_file_paths, parse_grep_matches};
    use crate::domain::LineNumber;

    #[test]
    fn parses_nul_delimited_files_and_grep_records() {
        let files = parse_file_paths(b"src/main.rs\0weird name.txt\0")
            .unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(files.len(), 2);
        assert_eq!(files[1].as_bytes(), b"weird name.txt");

        let matches = parse_grep_matches(b"src/main.rs\x0012\0let needle = true;\n")
            .unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].line().map(LineNumber::value), Some(12));
        assert_eq!(matches[0].preview(), "let needle = true;");
    }

    #[cfg(unix)]
    #[test]
    fn newline_in_a_path_is_not_a_record_separator() -> Result<(), crate::git::GitError> {
        let paths = parse_file_paths(b"weird\nname.txt\0")?;
        assert_eq!(paths[0].as_bytes(), b"weird\nname.txt");
        Ok(())
    }

    #[test]
    fn rejects_incomplete_grep_records() {
        assert!(parse_grep_matches(b"src/main.rs\0not-a-line\0text\n").is_err());
        assert!(parse_grep_matches(b"src/main.rs").is_err());
    }
}
