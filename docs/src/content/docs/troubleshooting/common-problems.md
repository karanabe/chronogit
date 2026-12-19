---
title: Common problems
description: Find the symptom on screen, check the likely cause and resume browsing.
tags: [troubleshooting, errors, terminal]
sidebar:
  order: 1
---

## ChronoGit will not start

Run these checks in the directory you want to open.

```sh
chronogit --version
git --version
git rev-parse --show-toplevel
```

- **Command not found.** Check that Git and the [installed binary](/guides/getting-started/) are on `PATH`. Cargo normally installs executables in `~/.cargo/bin`.
- **Repository discovery fails.** The last command should print a working-tree root. Pass an existing directory inside it. A file or bare repository cannot be opened.
- **Configuration error.** Check the file and line in the diagnostic. If you supplied a path, verify it from the current directory. Check for [duplicate shortcuts](/reference/keymap/) or an invalid [scroll margin](/reference/cli/#display-settings).
- **`an interactive TTY is required`.** Run `chronogit` directly in a terminal with no pipes, redirection or output capture. Both input and output must be interactive.

## Changes is empty or misses a file

`No unstaged changes. Staged-only files are hidden.` means the index and working tree have no visible differences. Press `r` after saving, then check from a shell.

```sh
git status --short
git diff --cached
```

If the second command shows the edit, it is staged. If it was committed, open History with `Space 2`. New ignored files stay hidden. See [what Changes includes](/guides/changes/).

## A pane is missing or the keys seem stuck

| Symptom | Try this |
| --- | --- |
| Size warning | Enlarge the terminal to at least 80 × 24. `Q` and `Ctrl-C` still quit. |
| An enlarged diff covers the file list in Changes | Press `q` to return to the file list and diff preview. |
| `Ctrl-h` behaves like Backspace | Use `Ctrl-k` or `Ctrl-w k`. Some terminals send identical bytes. |
| Letters appear in Search | `Esc` cancels input. `Enter` selects Results, then a second `Enter` opens the file. |
| `Esc` hides highlights but leaves a window open | Press it again or use `q`. `n` resumes the previous search. |

## A diff is missing or incomplete

- **No change in a tree entry.** `Space t` includes unchanged files. Press it again to return to changed files.
- **Binary summary or plain text.** Binary content has no text patch. Unrecognized or [large inputs](/reference/safety-and-limits/) may have no syntax colors.
- **Git error.** Check that the file still exists and is readable. Close enlarged views and press `r` to retry.
- **Truncated or timed out.** A patch stops at 8 MiB and a Git command at 30 seconds. In a shell, use Git to inspect a single file or smaller comparison. Incomplete lists are rejected.

## Code navigation returns no results

Check the [enabled profile](/reference/lsp/) and server executable. Use one profile per extension. Focus a complete UTF-8 file in Code and retry after indexing. A server may lack the requested feature. External definitions cannot be opened.

## The terminal was not restored

A forced kill can skip cleanup. After ChronoGit has stopped and you are back at the shell, run `reset`. If typing still does not echo, run `stty sane`. For a reproducible issue, record the OS, terminal, multiplexer, ChronoGit version and exit key.
