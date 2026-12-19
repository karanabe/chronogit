---
title: Safety and limits
description: Check which operations can change files, which external programs run, and how large results are handled.
tags: [safety, limits, Git]
sidebar:
  order: 5
---

## What can change on disk?

| Operation | Effect |
| --- | --- |
| Browse, search, read a commit or list branches | Read-only. A historical file comes from Git's object database without checking it out. |
| Confirm another local branch with `Space b` and `Enter` | Git updates `HEAD`, the index and the working tree. |
| Request code information after starting with `--lsp` | A separate language server runs with its own behavior and permissions. |

[Switch branches](/guides/navigation/) only in a trusted repository. Git checks for conflicting edits. ChronoGit disables hooks, recursive submodule updates and remote branch guessing for the switch. It never forces, merges or automatically stashes. Configured checkout filters may still run.

[Language servers](/reference/lsp/) can evaluate build scripts or procedural macros, run project tooling, fetch dependencies and write caches. ChronoGit does not download servers. It starts the selected user-configured executable directly, with no shell expansion.

## How browsing works

- ChronoGit runs a fixed set of Git commands directly. Paths are separate arguments with literal path matching. It disables optional locks, prompts, pagers, color, external diff, text conversion and filesystem monitors.
- Current file reads start at the working-tree root and reject symbolic links anywhere in the path. Historical reads use a validated hexadecimal object ID and relative path. Unix path bytes are preserved even when a name cannot be displayed exactly.
- Key bindings cannot run shell commands. Other programs can still edit files. Use `r` after an external change.

## Display and Git limits

| Resource | Limit |
| --- | --- |
| Terminal | 80 × 24 minimum. Changes shows both panes at 110 columns. |
| History / file history | 200 commits per page / up to 200 for the path |
| File content / Git standard output | 8 MiB per file or command |
| Git standard error / duration | 64 KiB / 30 seconds per command |
| Concurrent Git reads | 2 |
| Wait after a selection / search edit | 75 ms for diffs / 100 ms for repository search |
| Diff cache | 16 entries, 16 MiB total |
| Syntax highlighting | Falls back to plain text above 512 KiB, 10,000 lines or 4 KiB on a line |
| Key sequence / jump history | 750 ms / 64 locations |

An oversized text patch is marked as truncated. Incomplete status, log and tree output is rejected. For timeouts or read errors, see [troubleshooting](/troubleshooting/common-problems/).

## Language server limits

| Resource | Limit |
| --- | --- |
| Active sessions | 4 profile/workspace pairs. The least recently used closes first. |
| Synchronized content | 1 complete UTF-8 file per session, up to 8 MiB |
| Message body / response headers | 8 MiB in either direction / 16 KiB |
| Outgoing queue / retained standard error | 64 messages per session / last 16 KiB |
| Initialization / lookup / shutdown grace period | 30 / 15 / 2 seconds |
| Hover text | 262,144 characters |

## Scope

ChronoGit supports interactive Linux and macOS terminals in non-bare repositories. It has no editor, plugin runtime, staged diff, stage, restore, commit, reset or branch creation. Use other tools for remotes, pull requests, blame, stashes, other merge parents, submodule contents and machine-readable export.
