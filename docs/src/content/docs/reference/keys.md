---
title: Keyboard shortcuts
description: Look up the default keys by task, from switching views to moving inside a line.
tags: [keyboard, Vim, reference]
sidebar:
  order: 1
---

For `Space 2`, press Space then 2. For `Ctrl-j`, hold Ctrl and press j. Ordinary sequences expire after 750 ms. Find and mark commands wait for a character or `Esc`. Prefix a motion with a count, for example `5j` or `3n`.

## Views and panes

| Keys | Action |
| --- | --- |
| `Space 1` / `Space 2` | Changes / History |
| `Space 3` / `Space 4` | Graph / Code |
| `Space b` | Choose a local branch. `Enter` switches and updates the working tree. |
| `Ctrl-j` / `Ctrl-l` | Next pane |
| `Ctrl-k` / `Ctrl-h` | Previous pane |
| `Ctrl-w w` / `Ctrl-w W` | Next / previous pane. `Ctrl-w` followed by a direction also works. |
| `Enter` | Open the selection. Inside enlarged text, go to the next line's first nonblank. |
| `r` / `F1` | Refresh the view / toggle help |
| `q` / `Esc` | Back immediately / cancel input or dismiss search highlights before going back |
| `Q` / `Ctrl-C` | Quit. During search input use `Ctrl-C`. |

## History and diffs

| Keys | Action |
| --- | --- |
| `Space m` | History message or diff. In Graph or the body layout, open or close the message. |
| `Space B` / `Space t` | Toggle History body layout / changed files and commit tree |
| `[c` / `]c` | Previous / next block of changes |
| `Space v` | Open the full file from a focused diff or source |
| `Space d` | In the full file, show or hide change annotations |
| `Space w` | Toggle soft wrapping in diffs and source. Off initially, shared for this session. |

## Search

| Keys | Action |
| --- | --- |
| `Space f` / `Space g` | Working-tree paths / literal text |
| `/` / `?` | Search this document forward / backward |
| `n` / `N` | Repeat / reverse the search |
| `*` / `#` | Search for the whole word under the cursor forward / backward |
| `g*` / `g#` | Same, allowing partial words |

## Move and scroll

| Keys | Action |
| --- | --- |
| `j` / `k` | Down / up. Also `Ctrl-n` / `Ctrl-p` or arrow keys. |
| `h` / `l` | Left / right in text, previous / next pane in lists |
| `Backspace` | Left across line breaks. In a prompt, delete a character. |
| `gg` / `G` | First / last line or item. `41G` targets line 41. |
| `Ctrl-Home` / `Ctrl-End` | Start / end of document |
| `Ctrl-u` / `Ctrl-d` | Half page up / down |
| `Ctrl-b` / `Ctrl-f` | Page up / down. Also PageUp / PageDown. |
| `Ctrl-y` / `Ctrl-e` | Scroll up / down one line |
| `H` / `M` / `L` | Move to the top / middle / bottom visible line |
| `zt` / `zz` / `zb` | Position the current line or selection near the top / middle / bottom |
| `z Enter` / `z.` / `z-` | Position as above and go to the first nonblank |
| `z+` / `z^` | Position the next / previous window |
| `zh` / `zl` | Scroll left / right |
| `zH` / `zL` / `zs` / `ze` | Scroll half a screen left / right, or align cursor at left / right edge |

Wrapping keeps the original line numbers and search positions. Horizontal scrolling has no visible effect while wrapped. Commit messages stay unwrapped. `zt` and `zb` respect the [scroll margin](/reference/cli/#display-settings), normally two rows.

## Words, lines and structure

| Keys | Action |
| --- | --- |
| `w` / `b` / `e` / `ge` | Next / previous word start, next / previous word end |
| `W` / `B` / `E` / `gE` | Same motions for whitespace-separated words |
| `0` / `^` / `$` / `g_` | Start, first nonblank, end, last nonblank |
| `g0` / `g^` / `g$` / `g End` | Corresponding screen positions |
| `gm` / `gM` / `\|` | Middle of screen / line, or go to a numbered column |
| `-` / `+` / `_` | First nonblank on previous / next / counted line |
| `f` / `F` / `t` / `T` | Type a character to land on it or stop just short. Uppercase searches backward. |
| `;` / `,` | Repeat / reverse that character search |
| `50%` / `go` | Go halfway through the document / go to a byte offset (one-based) |
| `(` / `)` / `{` / `}` | Previous / next sentence or paragraph |
| `[[` / `]]` / `[]` / `][` | Previous / next section start or end |
| `%` / `g%` | Match a pair forward / backward |
| `[(` / `[{` / `])` / `]}` | Unmatched opening / closing delimiter |
| `[m` / `[M` / `]m` / `]M` | Previous / next method boundaries |
| `[#` / `]#` / `[*` / `]*` | Preprocessor or comment boundaries. `[/` and `]/` also find comments. |

## Code marks and language servers

| Keys | Action |
| --- | --- |
| `ma` / `'a` / `` `a `` | Set mark a, jump to its line or exact position |
| `g'a` / `` g`a `` | Jump without changing jump history |
| `['` / `]'` / `` [` `` / `` ]` `` | Previous / next lowercase mark by line or exact position |
| `Ctrl-o` / `Ctrl-i` | Older / newer jump. Tab also moves forward. |
| `Space s` / `K` | Symbol list / hover information |
| `gd` / `gi` / `gy` / `gD` | Definition / implementation / type definition / declaration |

For examples see [search](/guides/search/), [Code](/guides/code-viewer/) and [language server setup](/reference/lsp/). To change a shortcut, see [keymap configuration](/reference/keymap/).
