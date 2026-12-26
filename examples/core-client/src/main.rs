//! Run from a checkout with cargo run --manifest-path examples/core-client/Cargo.toml -- .

use std::path::PathBuf;

use chronogit_core::git::{GitError, ReadOnlyRepository, SystemGitRunner};

fn main() -> Result<(), GitError> {
    let start = std::env::args_os()
        .nth(1)
        .map_or_else(|| PathBuf::from("."), PathBuf::from);
    let repo = ReadOnlyRepository::discover(SystemGitRunner, &start)?;
    let status = repo.status()?;
    println!("{}  {:?}", repo.root(), status.head);

    let files = repo.repository_files()?;
    for path in &files {
        println!("{}", path.display().escape_debug());
    }

    if let Some(path) = files.first() {
        let file = repo.file_content(path)?;
        println!("\nPreview of {}", path.display().escape_debug());
        for (number, line) in file.numbered_lines().take(10) {
            println!("{number}  {}", line.escape_debug());
        }
        if let Some(message) = file.message() {
            println!("{}", message.escape_debug());
        } else if file.is_empty() {
            println!("Empty file");
        } else if file.is_truncated() {
            println!("File exceeds the read limit");
        }
    }

    for change in &status.changes {
        println!(
            "\n{:?} {}",
            change.area(),
            change.path().display().escape_debug()
        );
        let patch = repo.change_diff(change)?;
        for line in patch.lines() {
            let old = line.old_line().map(|n| n.to_string()).unwrap_or_default();
            let new = line.new_line().map(|n| n.to_string()).unwrap_or_default();
            println!("{old:>5} {new:>5}  {}", line.text().escape_debug());
        }
        if let Some(message) = patch.message() {
            println!("{}", message.escape_debug());
        }
        if patch.is_truncated() {
            println!("Patch exceeds the output limit");
        }
    }
    Ok(())
}
