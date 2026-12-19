---
title: Review unstaged changes
description: Check edits on disk, see which lines are still unstaged, and refresh after a save.
tags: [changes, diff, worktree]
sidebar:
  order: 3
---

Run `chronogit` in the repository or press `Space 1`. **Changes** compares the index (what you have staged for the next commit) with the working tree (files on disk).

## Read a file

1. Select a path in **Unstaged changes** with `j` or `k`. At 110 columns or wider, its diff appears on the right.
2. Press `Enter` to enlarge the diff at any width. `+` marks an addition and `-` a removal. The two number columns show the old and new line numbers.
3. Move between blocks of changes with `]c` and `[c`. Use `Space w` to wrap long lines.
4. On an added line, press `Space v` to see the surrounding file on disk. In **changes** mode, deleted lines appear alongside the new text. `Space d` switches to **new state**, which hides them. Press it again to compare.
5. Press `q` to return to the enlarged diff and `q` again to select another file.

To scroll the preview without enlarging it, move into it with `Ctrl-j` and back with `Ctrl-k`. At 80–109 columns this also switches the visible pane.

## Check what is missing

Suppose you staged an edit to `Cargo.toml`, then edited another line in the same file. Only the second edit appears here.

```text
HEAD -> index -> working tree
   staged    unstaged
                ^
             Changes
```

| File state | What you see |
| --- | --- |
| Tracked | Edits and deletions since staging, plus renames, copies or type changes reported by Git |
| New and untracked | The whole file as added, unless ignored |
| Staged only | No entry. Use `git diff --cached` in a shell. |
| Conflicted | Working-tree status and the available diff |
| Binary | A summary |

An empty list can mean everything is staged. Check `git status --short` before assuming there are no edits.

## Refresh after saving

Close the enlarged view and press `r`. ChronoGit rereads the file list, clears cached diffs and keeps the selected path if it still exists. This also helps if an editor or [coding agent](/guides/agents/) moved a file while you were reading it.

For a truncated patch or a read error, see [troubleshooting](/troubleshooting/common-problems/).
