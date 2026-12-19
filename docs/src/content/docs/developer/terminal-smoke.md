---
title: Manual terminal checks
description: Verify real keyboard input, rendering and shell restoration on Linux and macOS before release.
tags: [testing, terminal, checklist]
sidebar:
  order: 2
---

## Prepare a reproducible session

Use a color terminal with a UTF-8 locale on each platform. Record the revision, OS version, terminal, multiplexer, dimensions and keymap. From a clean ChronoGit checkout, install the revision and save the terminal settings in the same shell you will use for testing.

```sh
cargo install --path . --locked
before_stty=$(stty -g)
printf 'locale=%s term=%s\n' "${LC_ALL:-${LANG:-unset}}" "${TERM:-unset}"
```

Choose a disposable non-bare repository with an unstaged text edit, a Unicode filename and text, two nested directories, binary changes and root, ordinary and merge commits. Include wide characters, tabs and long lines. The [ChronoGit example](/guides/getting-started/) covers an ordinary commit but lacks a merge in the example history.

In that test repository, record the following baseline. Repeat it after each browsing session. Look for `stty OK` and unchanged Git output. Also compare index entries and working-tree file contents.

```sh
test "$(stty -g)" = "$before_stty" && printf 'stty OK\n'
git rev-parse HEAD
git status --short
git diff
git diff --cached
```

## Check the physical keys

The following block temporarily disables echo. Once it starts waiting, press **Ctrl-h, Ctrl-j, Ctrl-k, Ctrl-l, Backspace** in that order. It restores the settings after five bytes.

```sh
pane_stty=$(stty -g)
trap 'stty "$pane_stty"' 0 1 2 15
stty raw -echo
od -An -t x1 -N 5
stty "$pane_stty"
trap - 0 1 2 15
```

Record the bytes. One possible result is `08 0a 0b 0c 7f`. If Backspace and Ctrl-h both send `08`, record that ambiguity. Check `Ctrl-w h` as an alternative.

## Walk through the views

Run `chronogit` with the built-in keys. Test at 140 × 40 and 80 × 24. In every view and detail window, verify that `Ctrl-j` and `Ctrl-l` advance one pane, `Ctrl-k` and `Ctrl-h` go back, and focus stops at the edges. Repeat with `Ctrl-w` sequences. Check that single overlays never move a hidden pane.

### Changes

1. Move rapidly between files. The final patch must match the selection. Check Unicode alignment, syntax colors and the current-line marker.
2. Verify that addition, removal and hunk backgrounds reach the border without spilling into the next pane. Context and headers stay distinct. Repeat in an enlarged diff.
3. Resize from 140 × 40 to 80 × 24. Check that the file list stays above the diff and both span the terminal width as focus moves. Resize below 80 × 24 and back. The warning must clear and focus must recover.
4. In the diff, `Space v` must open the working copy. `Space d` hides and restores deleted lines without moving the source position. Without LSP, `Space s` should give a notice.
5. Open help with `F1`, close with `q` and quit with `Q`. Verify the baseline, input echo, cursor, mouse behavior and previous screen.

### History and Graph

1. Start with `chronogit --view history`. Check root, ordinary and merge comparisons against [the expected parents](/guides/history/). Verify three rows and readable long subjects and paths.
2. On a commit, `Enter` selects files and previews a diff. `Ctrl-k` restores the message. `Ctrl-j` preserves it. `Space m` changes the preview in place. Test message scrolling and search.
3. Open text and binary patches. On a slow text patch, try `Ctrl-d` before loading finishes. Check `[c`, `]c`, counts, word and structural motions, `Enter` and `q`. Use `0` and `$` to check pinned line numbers, then `Space w` to check wrapping, cursor and search positions in the pane and enlarged window.
4. Verify that `Space v` reads the selected revision. Toggle `Space d`. Close overlays. Try the `Space B` body layout and, back in standard History, expand two levels with `Space t` and `Enter`.
5. In Graph (`Space 3`), check parent lanes and `Space m`. Press `Enter` twice to open details and enlarge a diff, then `q` twice to return. Repeat with `Esc`. Quit with `Ctrl-C` and repeat the shell checks.

### Repository search and Code

1. From each Git view, use `Space f` and `Space g`. Check live updates, empty queries and literal `q`, `Q`, spaces and `jj`. Move to Results with `Enter` or `Ctrl-j`. Return to edit the preserved query with `Ctrl-k`, `Ctrl-h` or `Ctrl-w k`.
2. Open a result. Check current content and matching line, change the selected commit and verify the historical diff. Enlarge and close it. Return to the original view.
3. Repeat from Code (`Space 4`). The result should reveal the file in the tree. Test nested expansion, rapid selections, marks across files and counted jumps. Check summaries or truncation for binary, symlink, deleted and over-8-MiB files.
4. With a trusted [language server](/reference/lsp/), check `K`, `gd`, `gi`, `gy`, `gD` and history using `Ctrl-o` / `Ctrl-i`. A new jump discards forward history. Verify `Space s` from Code, current content and a diff, including changed symbols and the full-file row. Record unavailable features.

## Test search cancellation and key overrides

Run these checks in both sizes, in panes and enlarged views where applicable.

- In source, full files and diffs, search with `/` and `?`. Test multiple matches on one line, Japanese, whitespace and horizontal scrolling. Only matching strings should be marked. `Esc` hides highlights, `n` / `N` restore them, and counts wrap. Confirm that a no-match search adds no extra dismissal.
- In those documents and messages, cancel empty input with Backspace. Delete the last character and type a replacement. A second Backspace on empty input cancels. Check empty `Enter`, visible and hidden prior matches, position, focus and input cursor. Repeat with `Esc` and test pending find and mark commands.
- Verify help, search, hover and target lists close before underlying content. Compare `q` with default `Esc`. Try temporary maps with `close = x`, `close = q, esc` and `close = x` plus `refresh = esc`.
- Test default and explicit [keymaps](/reference/keymap/). Replace each focus direction alone and together, retaining selected aliases. Duplicate keys and prefix conflicts must fail before the terminal changes mode.

## Record the results

Record failed steps, confusing behavior and anything skipped. Each platform needs a human tester. Automated checks alone cannot sign off a release.

| Check | Linux | macOS |
| --- | --- | --- |
| OS, terminal and revision | | |
| Input, color, Unicode, resize | | |
| Git state preserved | | |
| `Q` and `Ctrl-C` cleanup | | |
| Tester and date | | |

Return to the [release procedure](/developer/release/).
