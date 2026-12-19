---
title: Read working-tree files
description: Browse the files on disk, return to a marked line, and optionally jump to a definition.
tags: [code, files, LSP]
sidebar:
  order: 6
---

Open **Code** with `Space 4` or `chronogit --view code`. It shows tracked files and untracked files that Git does not ignore. This includes edits you have saved since the last commit. For the file at an earlier revision, use [History](/guides/history/).

## Open a file in the tree

In ChronoGit's own checkout, follow the path `src/main.rs` to see how the program starts.

1. In **Working tree**, use `j` or `k` to select `src` and `Enter` to expand it. Directories come first. Press `Enter` again on a directory to collapse it.
2. Select `main.rs`. The lower pane loads the file. Press `Ctrl-j` to read there or `Enter` to enlarge it.
3. Type `/Cli::parse` and press `Enter`. This is where ChronoGit reads your command line. Move with the arrows or `h`, `j`, `k`, `l`. `Space w` wraps long lines.
4. In the enlarged window, `Enter` moves to the first nonblank character on the next line. `q` closes the window. Use `Ctrl-k` from the lower pane to return to the tree.

If you know the path, [search for it](/guides/search/) with `Space f` to reveal it in the tree. Press `r` in Code after saving in an editor. Deleted tracked files may remain listed. Binary files, missing files and symbolic links show summaries.

## Keep your place

In the code, type `ma` to mark the current position as `a`. Press `G` to jump to the end, then `'a` to return to the first nonblank character on the marked line. Use `` `a `` to return to the exact column.

`Ctrl-o` and `Ctrl-i` go back and forward through jumps, including searches and definition lookups. A new jump after going back replaces the forward history. See [more movement keys](/reference/keys/).

## Follow a definition with a language server

File browsing, search and marks work on their own. To ask for code information, [enable a language server](/reference/lsp/) for a trusted project first.

- In the Code pane or enlarged file, put the cursor on a name such as `Cli`. `K` shows information. Scroll with `j` and `k` and close with `q`.
- Use `gd` for the definition. If several locations appear, select one and press `Enter`. `Ctrl-o` takes you back.
- `Space s` lists symbols such as functions and types. Select one to jump there in the full file. The first row opens the file without selecting a symbol. `Space v` is the direct shortcut.

From a **diff**, `Space s` lists only symbols whose ranges contain added lines in the resulting file. A deletion alone may leave nothing to select. `Space v` works even without a language server.
