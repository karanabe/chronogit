---
title: キーマップ設定
description: keymap.conf でショートカットを追加し、標準キーを残す方法や競合の直し方を確認します。
tags: [キーボード, 設定, リファレンス]
sidebar:
  order: 3
---

## 今回の起動だけで試す

次の内容を `keymap.conf` として保存します。ファイル検索に `Alt-p`、折り返しに `Alt-w` を追加し、**元の Space から始まる操作も残す**例です。

```ini title="keymap.conf"
[bindings]
file_search = space f, alt-p
toggle_wrap = space w, alt-w
```

リポジトリ内で保存したファイルのパスを指定します。

```sh
chronogit --keymap ./keymap.conf
```

`Alt-p` でファイル検索が開けば設定が反映されています。`F1` に表示されるのは変更後も[標準のキー操作](/ja/reference/keys/)です。毎回使うには[設定ディレクトリ](/ja/reference/cli/#設定ファイルの場所)にファイルを置きます。ソースの `config/keymap.conf` にもコメント付きの例があります。

## 標準キーが置き換わる範囲

1 行書くと、その操作の割り当てが**すべて**置き換わります。順番に押すキーは空白で、同じ操作に使える複数の組み合わせはカンマで区切ります。`#` で始まる行はコメントです。

```ini
[bindings]
focus_previous = alt-h, ctrl-w h, ctrl-w k
focus_next = alt-l, ctrl-w j, ctrl-w l
```

この例では Alt でペインを移動でき、`Ctrl-w` から始まる 4 通りの操作も残ります。通常の閲覧中は `Ctrl-j` や `Ctrl-k` など、ここに書かなかったペイン移動のキーは使えなくなります。残したいものは同じ行に書き足してください。

- キーには 1 文字、または `space`、`comma`、`enter`、`esc`、`backspace`、`tab`、`up`、`down`、`left`、`right`、`home`、`end`、`pageup`、`pagedown`、`f1`〜`f255` を使えます。修飾キーには `ctrl-`、`alt-`、`shift-` を使います。
- 空の値、未知のキーや操作名、割り当ての重複、ほかの操作の先頭と重なる割り当ては起動時にエラーになります。たとえば `space f` が残っていると `space` 単独には割り当てられません。行をまたいで右に移動する操作には `cursor_right_wrap = \` などを使えます。
- `1`〜`9` は回数の入力に使うため先頭には置けません。`space 3` や `alt-3` と指定します。既存のキーを別の操作に移す場合は、元の操作の割り当ても変更してください。

## 特別なキーと旧版からの移行

検索の強調を `Esc` で消してから戻る動作を残すには、`close` を設定しないでください。**`close = q, esc` と書くだけでも、両方のキーですぐに閉じるようになります。** `close = x` にすると、通常の閲覧中の `q` と `Esc` はほかの操作に使えます。

`Ctrl-C` は常に終了です。検索の入力中や文字の指定待ちでは `Esc` が取り消しになります。検索欄では `q` と `Q` は文字として扱われ、通常の `Ctrl-h` と `Ctrl-l` の割り当ては効きません。リポジトリ検索では `Ctrl-j` で確定し、`Ctrl-k` は何もしません。本文検索では `Ctrl-j` と `Ctrl-k` で入力を取り消し、次か前のペインに移ります。本文の拡大表示中は背後のペインには移りません。

古い設定を使っている場合は、次の変更を確認してください。

- **0.6** で操作の先頭キーがバックスラッシュから Space に変わり、Ctrl と 1 文字でペインを移動できるようになりました。
- **0.7** で `Space b` がブランチ切り替えになり、History の本文表示は `Space B` に移りました。
- **0.8** で上下 2 行の[余白](/ja/reference/cli/#表示設定)、**0.9** で `Space w` による折り返しが加わりました。

## 操作名一覧

### 画面と検索

| 操作 | 設定名 |
| --- | --- |
| 画面とブランチ | `quit`, `show_changes`, `show_history`, `show_graph`, `show_code`, `switch_branch` |
| ペイン移動 | `focus_previous`, `focus_next` |
| 再読み込み、開く、戻る | `refresh`, `activate`, `close` |
| 履歴とヘルプ | `toggle_message`, `toggle_details`, `toggle_tree`, `toggle_help` |
| 折り返し | `toggle_wrap` |
| 関数や型の一覧と全文表示 | `symbol_context`, `open_full_file`, `toggle_full_file_mode` |
| リポジトリ検索 | `file_search`, `content_search` |
| 本文検索 | `search_forward`, `search_backward`, `next_match`, `previous_match` |
| 単語検索 | `search_word_forward`, `search_word_backward`, `search_partial_word_forward`, `search_partial_word_backward` |

### 本文の移動

| 操作 | 設定名 |
| --- | --- |
| 基本移動 | `move_up`, `move_down`, `move_top`, `move_bottom`, `move_bottom_end`, `cursor_left`, `cursor_right`, `cursor_left_wrap`, `cursor_right_wrap` |
| 行内の位置 | `line_start`, `first_non_blank`, `line_end`, `last_non_blank` |
| 列、バイト位置、割合 | `screen_line_start`, `screen_first_non_blank`, `screen_line_end`, `screen_last_non_blank`, `screen_middle`, `line_middle`, `column`, `byte_offset`, `buffer_percentage` |
| 単語 | `word_forward`, `word_backward`, `word_end_forward`, `word_end_backward` |
| 空白区切りの語 | `big_word_forward`, `big_word_backward`, `big_word_end_forward`, `big_word_end_backward` |
| 文字検索 | `find_forward`, `find_backward`, `till_forward`, `till_backward`, `repeat_character_search`, `reverse_character_search` |
| 空白を除いた行頭 | `previous_line_first_non_blank`, `next_line_first_non_blank`, `counted_line_first_non_blank` |
| 文と段落 | `sentence_forward`, `sentence_backward`, `paragraph_forward`, `paragraph_backward` |
| 節 | `section_start_backward`, `section_start_forward`, `section_end_backward`, `section_end_forward` |
| 括弧と対応箇所 | `matching_pair`, `matching_pair_backward`, `unmatched_paren_backward`, `unmatched_brace_backward`, `unmatched_paren_forward`, `unmatched_brace_forward` |
| メソッド | `method_start_backward`, `method_end_backward`, `method_start_forward`, `method_end_forward` |
| 指令とコメント | `preprocessor_backward`, `preprocessor_forward`, `comment_backward`, `comment_forward` |

### スクロールとジャンプ

| 操作 | 設定名 |
| --- | --- |
| 画面内の行と変更箇所 | `window_top`, `window_middle`, `window_bottom`, `previous_diff_change`, `next_diff_change` |
| スクロール | `half_page_up`, `half_page_down`, `page_up`, `page_down`, `scroll_line_up`, `scroll_line_down`, `scroll_left`, `scroll_right` |
| 列を保って表示位置を変更 | `cursor_to_window_top`, `cursor_to_window_middle`, `cursor_to_window_bottom` |
| 空白を除いた行頭に移動して表示位置を変更 | `cursor_to_window_top_first_non_blank`, `cursor_to_window_middle_first_non_blank`, `cursor_to_window_bottom_first_non_blank` |
| 前後の画面 | `next_window_top`, `previous_window_bottom` |
| 横方向の位置 | `scroll_half_screen_left`, `scroll_half_screen_right`, `cursor_to_window_left`, `cursor_to_window_right` |
| 印とジャンプ | `set_mark`, `jump_mark_line`, `jump_mark_exact`, `jump_mark_line_without_history`, `jump_mark_exact_without_history` |
| 前後の印 | `previous_mark_line`, `previous_mark_exact`, `next_mark_line`, `next_mark_exact` |
| カーソル位置の解説 | `lsp_hover` |
| 定義と実装 | `go_to_definition`, `go_to_implementation` |
| 型定義と宣言 | `go_to_type_definition`, `go_to_declaration` |
| 移動履歴 | `semantic_back`, `semantic_forward` |
