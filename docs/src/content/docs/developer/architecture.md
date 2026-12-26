---
title: How a key press becomes a diff
description: Trace one History selection through the Rust workspace and find the code responsible for each step.
tags: [architecture, Rust, development]
sidebar:
  order: 1
---

In the [first diff walkthrough](/guides/getting-started/), pressing `j` in **Changed files** moves the selection from `Cargo.lock` to `Cargo.toml`. The selection can change before Git returns the patch. ChronoGit therefore tracks which request belongs to the current selection.

## Shared Git library

Both the terminal and external Rust applications use `crates/chronogit-core`.
Paths beginning with `git/` and Git domain types under `domain/` below are
relative to that crate's `src/`. Language-server types stay in the application.
The Core library supports native Windows with Git for Windows, Linux and macOS.

Use `ReadOnlyRepository::discover(SystemGitRunner, start)` from
`chronogit_core::git`. Call `status()` for HEAD, the current branch and all
changed sides. A partially staged file has two rows. Pass the selected row to
`change_diff()`. The TUI uses `changes()` for unstaged and untracked rows
and enables `branch-switch` for confirmed switches. The standalone client
in `examples/core-client` depends only on Core.

## Follow a request

```mermaid
flowchart TD
    accTitle: From selection to rendered patch
    accDescr: A key changes AppState immediately. Git work runs asynchronously and returns an event. The state accepts a matching result and the terminal renders the updated view.
    Key["j → KeyMapper"] --> State["AppState"]
    State --> Screen["ratatui"]
    State -->|GitEffect| Worker["EffectExecutor"]
    Worker --> Git["GitService"]
    Git -->|Event| State
```

1. `src/tui.rs` receives a crossterm event. `tui/keymap.rs` maps it to an `Action` using the current input context. A search prompt would take `j` as text.
2. `app/update.rs` dispatches the action. `app/update/navigation.rs` checks for an overlay before using the focused pane. In **Changed files**, `app/update/list.rs` moves the selection and requests a preview if the path changed. The selected commit, baseline and path form a `DiffTarget`.
3. A cached diff can render immediately. Otherwise `LoadState` records a pending `RequestId` and the reducer returns work as an `AppEffect`. `app/effect.rs` delays rapid diff requests and limits concurrent Git reads.
4. `git/service.rs` chooses a typed `GitCommand`. `git/runner.rs` runs Git. `git/parse/patch.rs` tracks old and new line counts within each hunk so header-like source lines retain their positions.
5. The event loop delivers a completion `Event`. Only a matching request can replace the current result. `tui/render.rs` draws the ready patch or a recoverable error.

To test a race, request A, select B, then deliver A's result last. B must stay visible. Check failures as well as successful completions. Refresh clears the diff cache.

## Choose the right data source

| Screen | Comparison or content |
| --- | --- |
| Changes | Index → working tree. An untracked path starts at `/dev/null`. |
| History and Graph | First parent → commit. A root commit starts at the empty tree. |
| History tree | Children loaded by object ID on expansion, cached for that commit |
| Code tree | Tracked and non-ignored paths loaded together, then expanded in memory |
| File history | Current content until the selected commit changes, then that commit's patch for the path |

`domain/` keeps filesystem roots, repository paths, object IDs and file revisions separate. Preserve Unix path bytes until display and keep full validated hexadecimal IDs. `git/parse/` reads NUL-delimited records. Reject incomplete structured results. Truncated text patches can retain complete lines with a visible warning.

`app/source_view.rs` maps a diff position to the resulting file. A working-tree diff needs a fresh disk read on reopening. A commit's file can be reused by immutable identity. Inserted deletion rows affect display coordinates only. Keep source coordinates stable when toggling annotations or wrapping.

## Where to make a change

Paths below are relative to `src/` unless otherwise noted. Module roots such as `app.rs` declare children in `app/`.

| Change | Start here |
| --- | --- |
| Startup, flags or settings | `main.rs`, `cli.rs`, `config.rs`, `error.rs` |
| Keys and focus | `tui/keymap.rs`, `tui/keymap/config.rs`, `app/update/navigation.rs` |
| List selection and document movement | `app/update/list.rs`, `app/update/document.rs` |
| Layout, rendering or colors | `layout.rs`, `tui/render.rs`, `tui/graph.rs`, `tui/highlight.rs` |
| Local or repository search | `app/search.rs`, `app/repository_search.rs` |
| Source, marks or jumps | `app/code_view.rs`, `app/source_view.rs`, `app/semantic_navigation.rs` |
| Loading and cancellation | `app/model.rs`, `app/effect.rs`, `app/update.rs` |
| Git operations | `git/command.rs`, `git/service.rs`, `git/runner.rs` |
| Server sessions | `lsp/config.rs`, `lsp/manager.rs`, `lsp/session.rs` |

### Text input and rendering

The workspace library `crates/vim-navigation` owns counts, pending character commands and pure motion over borrowed text. `app/vim.rs` adapts cursor and viewport coordinates. Keep its optional `EditableBuffer` out of ChronoGit. File and diff views stay read-only, and search input takes `jj` literally. See the library's `COMPATIBILITY.md` and `tests/vim_oracle.rs` for the Vim comparison.

Both the renderer and the reducer use `layout.rs`. Keep focus, viewport origin and selection separate. Vim motions and search borrow the same document lines. The cursor can reach a truncation notice, but search skips it. Match ranges are UTF-8 byte offsets. Map them through text sanitization and clipping before drawing. Dismissing a highlight must preserve the confirmed query and position.

### Git and branch switching

Use the closed command set with separate arguments. Preserve the [Git safeguards and resource limits](/reference/safety-and-limits/). Check `tests/git_service.rs` for comparisons of `HEAD`, status and file bytes across reads.

`app/branches.rs` handles the only Git mutation. Switching holds both Git worker permits, preventing overlapping reads. Completion resets repository state and reloads the view while preserving settings and request identity. Failure leaves the picker open for retry.

### Language servers

`LspManager` reuses a session per enabled profile and workspace. `lsp/protocol.rs` bounds JSON-RPC frames. `lsp/position.rs` converts UTF-8 byte columns to the negotiated encoding. `lsp/session.rs` handles initialization, capabilities, full-document synchronization and shutdown.

Cancellation is advisory. Check request identity, path, document revision and cursor when applicable before applying a result. Open repository-local targets through the same reader that rejects symbolic links. Report external or virtual locations as notices.

### Terminal cleanup

Startup validates the repository and configuration before entering raw mode. `tui/terminal.rs` restores the terminal on drop and via the panic hook. Normal exit restores it before waiting for language servers to stop. Run the [manual terminal checks](/developer/terminal-smoke/) when changing input, rendering or cleanup.
