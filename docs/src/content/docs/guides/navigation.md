---
title: Move between views and panes
description: Choose a view, tell which part of the screen has focus, and get back to the list.
tags: [keyboard, navigation, layout]
sidebar:
  order: 2
---

## Choose what to inspect

Press `Space` and then the next key in quick succession. A digit on its own starts a movement count. Close any enlarged window with `q` first.

| Question | View | Keys |
| --- | --- | --- |
| What have I edited since staging? | [Changes](/guides/changes/) | `Space 1` |
| What did a commit change? | [History](/guides/history/) | `Space 2` |
| How are commits related? | [Graph](/guides/history/#graph) | `Space 3` |
| What is in the file on disk? | [Code](/guides/code-viewer/) | `Space 4` |

You can also [search the repository](/guides/search/) from any of these views. `F1` shows the built-in keys.

## Move focus

A pane is one framed area of the screen. The highlighted border shows which pane has focus. `j` and `k` move **within** it. `Ctrl-j` moves **to the next pane** and `Ctrl-k` returns to the previous one.

```text
History
   Commits
      | Ctrl-j    ^ Ctrl-k
      v           |
   Changed files
      | Ctrl-j    ^ Ctrl-k
      v           |
   Commit message / Diff
```

Try `Ctrl-j` twice in History, then `j`. Now you scroll the message and the selected commit stays put. `Enter` on a commit also moves down one pane, but switches the preview to its diff.

- `Ctrl-l` and `Ctrl-h` also move forward and back. Focus stops at the ends. If your terminal sends Backspace for `Ctrl-h`, use `Ctrl-k` or `Ctrl-w k`.
- In Changes the order is files → diff. Below 110 columns only the focused pane is visible. `Ctrl-k` brings back the files.
- In Code the tree sits above the file. Graph has a single list until you open a commit.

## Close a window or cancel input

| What you see | What to press |
| --- | --- |
| Help, enlarged diff or source | `q` closes the front window. Repeat to go back another level. |
| A search prompt with a cursor | `Esc` cancels typing. `q` and `Q` type letters here. |
| Highlighted matches in a diff or source | `Esc` clears the highlights. `n` resumes the search. |
| A main view | `Q` quits. `Ctrl-C` also quits during input. |

For scrolling, wrapping and Vim motions, see the [keyboard reference](/reference/keys/).

## Switch a local branch

:::caution[This changes the repository]
Confirming another branch updates `HEAD`, the index and the working tree. Git checkout filters may run. Use this only in a trusted repository. To inspect an older file, [open it from a diff](/guides/history/) instead.
:::

1. From a main view press `Space b` (lowercase). The `*` marks the current local branch. `Space B` (uppercase) changes the History layout.
2. Select an existing local branch with `j` or `k`. `r` reloads the list. `q` or `Esc` cancels.
3. Press `Enter` to switch and wait for the view to reload. Git keeps compatible local edits. If edits conflict or the branch is in use by another worktree, read the error in the list. ChronoGit never forces the switch, stashes edits or creates a local branch from a remote.
