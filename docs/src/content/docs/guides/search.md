---
title: Find a file and its history
description: Search by path or text, then choose between the working copy and earlier changes to that file.
tags: [search, files, history]
sidebar:
  order: 5
---

## Choose a search

| Keys | Scope | Case |
| --- | --- | --- |
| `Space f` | File paths in the working tree | Lowercase ignores case. An uppercase letter makes the whole query case-sensitive. |
| `Space g` | Literal text in working-tree files | Always case-sensitive. No regular expressions. |
| `/` or `?` | The text you are reading, forward or backward | Same rule as `Space f` |

Repository searches include tracked and non-ignored untracked files. Content search skips binary files. Neither search enters submodules or scans old versions, even when you start in History.

## Find Cargo.toml by name

1. In History (`Space 2`), press `Space f` and type `Cargo.toml`. Results update as you type.
2. Press `Enter` once to move to **Results**. The search cursor disappears. Use `j` or `k` to select the root file.
3. Press `Enter` again to open it. To edit the query instead, press `Ctrl-k` in **Results**.

```text
+ Search files
|> Cargo.toml
+ Results
|> Cargo.toml
|  crates/.../Cargo.toml
```

`Ctrl-j` also accepts the query. In **Results**, `h` and `l` leave the pane behind the search window unchanged. An empty file query lists all paths after `Enter`. An empty content query finds nothing. `Esc` cancels.

## Compare the file on disk with its history

When you start in Changes, History or Graph, the top pane lists up to 200 commits for this path. **The lower pane starts with the current file**, even when a commit is selected above it.

```text
+ History - Cargo.toml
|> a02a8279fa  deps: ...
|  142516c790  tui: ...
+ Current working tree content
| 1  [workspace]
```

Change the selection with `j` to see that commit's diff below. To inspect the first entry, move down and back up with `k`. At `a02a8279fa` you can now see [the dependency update](/guides/getting-started/). `Enter` enlarges what is shown below. `q` closes the enlarged view and another `q` takes you back.

The history follows the selected path. A new, untracked file can have no commits. Earlier names after a rename need a separate history lookup.

## Jump straight to a matching line

Start in [Code](/guides/code-viewer/) with `Space 4`. Press `Space g`, type `toml =`, then press `Enter`. Select the `Cargo.toml` hit and press `Enter` again. Code expands the tree and moves to that line in the working copy.

## Search within a document

With the text focused, type `/toml` and press `Enter`. `n` repeats in the same direction and `N` reverses it. The search wraps at either end. Start with `?` to search backward.

- While typing, Backspace removes a character. Press it again on an empty prompt to cancel. `Esc` also cancels and keeps the previous search. Empty `Enter` repeats that query.
- After confirming, `Esc` in a diff or source view hides matching highlights. `n` brings them back. A status like `/toml 1/3` without an input cursor means you can move normally.
