---
title: Customize key bindings
description: Add a shortcut, replace an action’s defaults, and resolve conflicts in keymap.conf.
tags: [keyboard, configuration, reference]
sidebar:
  order: 3
---

## Try a change for one run

Save this as `keymap.conf`. It adds `Alt-p` for file search and `Alt-w` for wrapping **while keeping** both Space sequences.

```ini title="keymap.conf"
[bindings]
file_search = space f, alt-p
toggle_wrap = space w, alt-w
```

From a repository, pass the path to your file.

```sh
chronogit --keymap ./keymap.conf
```

Press `Alt-p` to check that file search opens. `F1` shows the [built-in shortcuts](/reference/keys/) even with a custom map. To make your changes permanent, put the file in the [configuration directory](/reference/cli/#configuration-files). See `config/keymap.conf` in the source for a commented example.

## How replacement works

Each line replaces **all** bindings for one action. Separate keys in a sequence with spaces and alternatives with commas. A line starting with `#` is a comment.

```ini
[bindings]
focus_previous = alt-h, ctrl-w h, ctrl-w k
focus_next = alt-l, ctrl-w j, ctrl-w l
```

This moves pane controls to Alt and keeps four `Ctrl-w` sequences. All other focus keys, including `Ctrl-j` and `Ctrl-k`, are removed from normal browsing. To keep any of them, list them on the corresponding line.

- Use one character or `space`, `comma`, `enter`, `esc`, `backspace`, `tab`, `up`, `down`, `left`, `right`, `home`, `end`, `pageup`, `pagedown`, `f1` through `f255`. Modifiers are `ctrl-`, `alt-` and `shift-`.
- Empty values, unknown keys or actions, duplicate bindings and ambiguous prefixes fail at startup. A standalone `space` conflicts with every remaining Space sequence. For a right motion across lines you can use `cursor_right_wrap = \`.
- Digits `1`–`9` start counts. Use `space 3` or `alt-3` for bindings that need a number. To move a key to another action, reassign its original action too.

## Special keys and upgrades

Leave `close` unset for the default two-step `Esc` behavior in highlighted text. **Even `close = q, esc` makes both keys close immediately.** A replacement like `close = x` frees `q` and `Esc` during normal browsing.

`Ctrl-C` always exits. Prompt editing and waiting for a character have their own cancellation rules. While typing, `q` and `Q` are text, `Esc` cancels, and normal `Ctrl-h` / `Ctrl-l` bindings do not apply. `Ctrl-j` accepts a repository query and `Ctrl-k` does nothing there. In document search, `Ctrl-j` / `Ctrl-k` cancel input and request the next / previous pane. Single text windows keep focus.

If upgrading an older map, check these defaults.

- **0.6** moved the prefix from backslash to Space and added standalone pane controls.
- **0.7** assigned `Space b` to switching branches and moved the History body layout to `Space B`.
- **0.8** introduced the two-row [scroll margin](/reference/cli/#display-settings). **0.9** added `Space w` for wrapping.

## Action names

### Views and search

| Purpose | Action names |
| --- | --- |
| Views and branches | `quit`, `show_changes`, `show_history`, `show_graph`, `show_code`, `switch_branch` |
| Pane focus | `focus_previous`, `focus_next` |
| Refresh, open, back | `refresh`, `activate`, `close` |
| History and help | `toggle_message`, `toggle_details`, `toggle_tree`, `toggle_help` |
| Soft wrapping | `toggle_wrap` |
| Symbols and full file | `symbol_context`, `open_full_file`, `toggle_full_file_mode` |
| Repository search | `file_search`, `content_search` |
| Document search | `search_forward`, `search_backward`, `next_match`, `previous_match` |
| Word search | `search_word_forward`, `search_word_backward`, `search_partial_word_forward`, `search_partial_word_backward` |

### Text motions

| Purpose | Action names |
| --- | --- |
| Basic movement | `move_up`, `move_down`, `move_top`, `move_bottom`, `move_bottom_end`, `cursor_left`, `cursor_right`, `cursor_left_wrap`, `cursor_right_wrap` |
| Line positions | `line_start`, `first_non_blank`, `line_end`, `last_non_blank` |
| Columns, offsets and percentage | `screen_line_start`, `screen_first_non_blank`, `screen_line_end`, `screen_last_non_blank`, `screen_middle`, `line_middle`, `column`, `byte_offset`, `buffer_percentage` |
| Word | `word_forward`, `word_backward`, `word_end_forward`, `word_end_backward` |
| Whitespace-separated word | `big_word_forward`, `big_word_backward`, `big_word_end_forward`, `big_word_end_backward` |
| Character search | `find_forward`, `find_backward`, `till_forward`, `till_backward`, `repeat_character_search`, `reverse_character_search` |
| First nonblank | `previous_line_first_non_blank`, `next_line_first_non_blank`, `counted_line_first_non_blank` |
| Sentences and paragraphs | `sentence_forward`, `sentence_backward`, `paragraph_forward`, `paragraph_backward` |
| Sections | `section_start_backward`, `section_start_forward`, `section_end_backward`, `section_end_forward` |
| Delimiters | `matching_pair`, `matching_pair_backward`, `unmatched_paren_backward`, `unmatched_brace_backward`, `unmatched_paren_forward`, `unmatched_brace_forward` |
| Methods | `method_start_backward`, `method_end_backward`, `method_start_forward`, `method_end_forward` |
| Directives and comments | `preprocessor_backward`, `preprocessor_forward`, `comment_backward`, `comment_forward` |

### Scrolling and jumps

| Purpose | Action names |
| --- | --- |
| Visible lines and changes | `window_top`, `window_middle`, `window_bottom`, `previous_diff_change`, `next_diff_change` |
| Scroll | `half_page_up`, `half_page_down`, `page_up`, `page_down`, `scroll_line_up`, `scroll_line_down`, `scroll_left`, `scroll_right` |
| Position, keep column | `cursor_to_window_top`, `cursor_to_window_middle`, `cursor_to_window_bottom` |
| Position, first nonblank | `cursor_to_window_top_first_non_blank`, `cursor_to_window_middle_first_non_blank`, `cursor_to_window_bottom_first_non_blank` |
| Adjacent screen | `next_window_top`, `previous_window_bottom` |
| Horizontal positioning | `scroll_half_screen_left`, `scroll_half_screen_right`, `cursor_to_window_left`, `cursor_to_window_right` |
| Mark and jump | `set_mark`, `jump_mark_line`, `jump_mark_exact`, `jump_mark_line_without_history`, `jump_mark_exact_without_history` |
| Nearby marks | `previous_mark_line`, `previous_mark_exact`, `next_mark_line`, `next_mark_exact` |
| Hover | `lsp_hover` |
| Definition and implementation | `go_to_definition`, `go_to_implementation` |
| Type and declaration | `go_to_type_definition`, `go_to_declaration` |
| Jump history | `semantic_back`, `semantic_forward` |
