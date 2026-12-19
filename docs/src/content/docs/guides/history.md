---
title: Explore History and Graph
description: Read the reason for a change, check its parent, and open the file as it was committed.
tags: [history, commits, graph]
sidebar:
  order: 4
---

Open **History** with `Space 2` or `chronogit --view history`. The list follows parent links from `HEAD` and loads up to 200 commits at a time. Move to the end of the list to load the next page.

## Read the message alongside the files

Select a commit with `j` or `k`. The middle pane lists changed files. The bottom pane shows the subject, body and trailers of the commit message. Choose how to enter the middle pane.

| From **Commits** | What happens |
| --- | --- |
| `Enter` | Focus **Changed files** and preview a diff. |
| `Ctrl-j` | Move down and keep the current preview. Use this to read the message while choosing a file. |
| `Space m` | Toggle the preview between message and diff without moving focus. |

In the middle pane, press `Enter` on a file to enlarge its diff. Close it with `q`. Moving back up to **Commits** with `Ctrl-k` restores the message.

For commits with long descriptions, `Space B` puts the body in the middle and files at the bottom. `Space m` opens the complete message in a separate window here. Close it with `q`, then press `Space B` to restore the normal layout.

## Identify the two versions

In the [first diff](/guides/getting-started/), the title reads `Diff — first parent b14fb8681a`. Read it from left to right in this diagram.

```text
parent         selected
b14fb8681a --> a02a8279fa
toml 0.9.8     toml 1.2.1
```

The left side is the parent, or the empty tree for a root commit. For a merge, ChronoGit compares only the **first parent** with the merge result. To compare another parent, use Git separately.

## Read the file at the selected commit

1. In the enlarged `Cargo.toml` diff, move to the `+toml` line. Press `Space v`.
2. Check the title for `commit a02a8279fa`. The **changes** display puts deleted lines back in context and marks additions. `Space d` switches to **new state** so you can read the file exactly as it stood after the change.
3. Press `q` to return to the patch. Another `q` returns to the file list.

This reads a Git object without switching branches. [Code](/guides/code-viewer/) and [repository search](/guides/search/) read your working tree, which may have changed since then.

## Check what else existed

In standard History, `Space t` replaces the middle list with the whole tree at that commit. Move there with `Ctrl-j` from **Commits**. `Enter` expands or collapses a directory. On a file it requests that file's patch. An unchanged file therefore has no patch. Submodules appear as entries and cannot be expanded.

`Space t` restores the changed files. Choosing another commit resets the tree to its root.

## Graph

Press `Space 3` or start with `chronogit --view graph`. Each dot is a commit. Follow the lines to its parents. The stretch of ChronoGit history used here has a single lane.

```text
> * a02a8279fa  deps: ...
  * b14fb8681a  docs: ...
  * 82c804b19c  docs: ...
```

Use `Space m` to open or close the message. `Enter` on a commit opens its changed files above a diff. `Enter` on a file enlarges the patch. Press `q` once for the files and again for the graph.
