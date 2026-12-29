<h1 align="center">
  <img src="docs/public/chronogit-wordmark.svg" alt="ChronoGit" width="520" />
</h1>

<p align="center">Explore Git history, diffs, and source code in the terminal with Vim-style keys.</p>

<p align="center">
  <a href="https://chronogit.foundation2.dev/">Documentation</a> ·
  <a href="https://chronogit.foundation2.dev/ja/" lang="ja">日本語ドキュメント</a> ·
  <a href="https://chronogit.foundation2.dev/reference/keys/">Keyboard shortcuts</a>
</p>

Use ChronoGit to review unstaged edits or trace a file through its history.
Select a commit to read its message, inspect the patch, and open the full file
at that revision without checking it out.

![ChronoGit History showing commits, changed files, and the diff for src/git/command.rs](docs/src/assets/screenshots/ChronoGit1.png)

## Quick start

ChronoGit runs on Linux and macOS. You’ll need Git on your `PATH`, Rust 1.88
or later with Cargo, and an interactive terminal at least 80 columns wide
and 24 rows tall.

```sh
cargo install chronogit --locked
```

The default `syntax-highlighting` feature colors source code and diffs.
Add `--no-default-features` to the install command to skip the syntax engine
and its native Oniguruma dependency. Both builds include LSP support and
highlight search matches, additions, and deletions.

Open **History** from any directory in a Git working tree. You can inspect
a past commit even when you have no local edits.

```sh
chronogit --view history
```

1. Use `j` and `k` to select a commit. Its message appears below the file list.
2. Press `Enter` to focus **Changed files** and preview the diff. Select a file
   and press `Enter` again to enlarge its diff.
3. Press `q` to return to the file list or `F1` for help. Quit with `Q` or `Ctrl-C`.

The [first diff walkthrough](https://chronogit.foundation2.dev/guides/getting-started/)
uses a real commit from this repository to show how to spot a dependency update.

## Explore a repository

Run `chronogit` to open **Changes** in the current repository, or pass a path
with `chronogit /path/to/repository`. You can also start directly in **History**,
**Graph**, or **Code** with `--view history`, `--view graph`, or `--view code`.

To switch views while browsing, press and release `Space`, then press the number.

| View | Keys | What you can do |
| --- | --- | --- |
| [Changes](https://chronogit.foundation2.dev/guides/changes/) | `Space 1` | Review unstaged edits and untracked files. Press `r` to refresh after a save. |
| [History](https://chronogit.foundation2.dev/guides/history/) | `Space 2` | Switch between the commit message and diff with `Space m`. Press `Space v` in a diff to read the full file. |
| [Graph](https://chronogit.foundation2.dev/guides/history/#graph) | `Space 3` | Follow the lines from a merge to its parents. Press `Enter` on a commit to see what changed. |
| [Code](https://chronogit.foundation2.dev/guides/code-viewer/) | `Space 4` | Browse the working tree, read syntax-highlighted files, and mark lines to revisit. |

[Search the working tree](https://chronogit.foundation2.dev/guides/search/)
by file path with `Space f` or by literal text with `Space g`. In **Code**,
opening a text match takes you to that line. In the other views, opening a
result shows the current file alongside its commit history.

## What can change your working tree?

Browsing and searching are read-only. Use the following features only in
repositories you trust.

- Press `Space b` to list [local branches](https://chronogit.foundation2.dev/guides/navigation/#switch-a-local-branch).
  Press `q` or `Esc` to cancel. Confirming another branch with `Enter` updates
  `HEAD`, the index, and the working tree. Git keeps compatible edits and
  reports conflicts.
- [Language servers](https://chronogit.foundation2.dev/reference/lsp/) provide
  hover information, symbols, and jumps to definitions. ChronoGit never
  downloads servers and starts one only if you enable it with `--lsp`.
  A server can run project tools and write files.

## Embed the Git browser

[`chronogit-core`](crates/chronogit-core/README.md) provides the same Git
reader on Linux, macOS and native Windows with Git for Windows. The standalone
[example client](examples/core-client) lists paths, previews a file and shows
staged, unstaged and untracked patches. Run it from a checkout with
`cargo run --locked --manifest-path examples/core-client/Cargo.toml -- .`.

## Guides and reference

- [Move between views and panes](https://chronogit.foundation2.dev/guides/navigation/)
- [Review a coding agent’s edits](https://chronogit.foundation2.dev/guides/agents/)
- [Command-line options and settings](https://chronogit.foundation2.dev/reference/cli/)
- [Customize key bindings](https://chronogit.foundation2.dev/reference/keymap/)
- [Safety and limits](https://chronogit.foundation2.dev/reference/safety-and-limits/)
- [Troubleshooting](https://chronogit.foundation2.dev/troubleshooting/common-problems/)

## Contributing

To install from a local checkout, run `cargo install --path . --locked` at
the repository root. See the [contribution guide](CONTRIBUTING.md) for checks
and the [development guide](DEVELOPMENT.md) for architecture and module boundaries.

ChronoGit uses [`vim-navigation`](crates/vim-navigation/README.md), a standalone
Rust library for Vim motions and modal text input. Its
[compatibility guide](crates/vim-navigation/COMPATIBILITY.md) lists the supported
commands and how they’re tested.

### License

<sup>
Licensed under either of <a href="LICENSE-APACHE">Apache License, Version 2.0</a> or <a href="LICENSE-MIT">MIT license</a> at your option.
</sup>

<br>

<sub>
Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall
be dual licensed as above, without any additional terms or conditions.
</sub>
