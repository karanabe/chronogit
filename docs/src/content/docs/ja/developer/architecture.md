---
title: キー入力から差分表示まで
description: History でファイルを選んだときの処理を追い、修正したい機能の実装場所を探します。
tags: [設計, Rust, 開発]
sidebar:
  order: 1
---

[入門の例](/ja/guides/getting-started/)では、**Changed files** で `j` を押すと `Cargo.lock` から `Cargo.toml` に選択が移ります。Git が差分を返す前に、利用者が次のファイルを選ぶこともあります。この時間差が、画面の状態と Git の処理を分けている理由です。

## Git 閲覧ライブラリの共有

端末アプリと外部 Rust アプリは `crates/chronogit-core` を共用します。
このページの `git/` と `domain/` の Git 関連の型は、同クレートの `src/` 配下にあります。
言語サーバー関連の型はアプリ側に残ります。Core は Git for Windows を使う
Windows ネイティブ環境と Linux、macOS に対応します。

外部アプリでは `chronogit_core::git` の `ReadOnlyRepository::discover(SystemGitRunner, start)`
を使います。`status()` で HEAD、現在のブランチ、変更の一覧を取得できます。
部分ステージしたファイルは 2 行に分かれ、選んだ行を `change_diff()` に渡すと
その差分を取得できます。TUI は `changes()` で未ステージと未追跡の変更を表示し、
確認後のブランチ切り替えに `branch-switch` 機能を使います。
`examples/core-client` は Core だけに依存する利用例です。

## 1 回の操作を追う

```mermaid
flowchart TD
    accTitle: ファイル選択から差分の描画まで
    accDescr: キー入力で AppState が変わり、画面が更新されます。Git の処理は非同期で進み、現在の要求に一致した結果だけが状態に反映され、再描画されます。
    Key["j → KeyMapper"] --> State["AppState"]
    State --> Screen["ratatui"]
    State -->|GitEffect| Worker["EffectExecutor"]
    Worker --> Git["GitService"]
    Git -->|Event| State
```

1. `src/tui.rs` が crossterm のイベントを受け取ります。`tui/keymap.rs` は入力中の状態に合わせてキーを `Action` に変換します。検索欄であれば `j` は入力文字です。
2. `app/update.rs` が操作を振り分けます。`app/update/navigation.rs` は、フォーカスのあるペインよりも前面のオーバーレイを優先します。**Changed files** では `app/update/list.rs` が選択を移し、パスが変わったときにプレビューを要求します。選択したコミット、比較元、パスの組が `DiffTarget` になります。
3. 差分がキャッシュにあればすぐ表示できます。なければ `LoadState` に待機中の `RequestId` を記録し、必要な処理を `AppEffect` として返します。`app/effect.rs` が連続した選択に対して少し待ち、Git の同時読み取り数を制限します。
4. `git/service.rs` が `GitCommand` を選び、`git/runner.rs` が Git を実行します。`git/parse/patch.rs` は差分の各まとまりで変更前後の残り行数を追い、見出しに似たソース行にも正しい行番号を割り当てます。
5. イベントループに完了を表す `Event` が届きます。現在の要求と一致した結果だけを反映し、`tui/render.rs` が差分または復旧可能なエラーを描画します。

競合のテストでは、A の差分を要求し、B を選び、A の結果を最後に届けます。A の読み込みが成功しても失敗しても、B の表示が残ることを確認します。再読み込み時は差分のキャッシュを消去します。

## 画面ごとに読み取り元を選ぶ

| 画面 | 比較対象や読み取り方法 |
| --- | --- |
| Changes | インデックスから作業ツリーへの差分。未追跡ファイルの比較元は `/dev/null` |
| History と Graph | 第 1 親からコミットへの差分。最初のコミットの比較元は空のツリー |
| History のツリー | 展開時にオブジェクト ID で子を取得し、コミットごとに保持 |
| Code のツリー | 追跡中のパスと無視対象外の未追跡パスをまとめて取得し、メモリ上で展開 |
| ファイル別履歴 | 最初は手元の内容。選択を変えた後はそのコミットでの対象パスの差分 |

`domain/` は作業ツリーのルート、リポジトリ内のパス、オブジェクト ID、ファイルの版を別の型で扱います。Unix のパスは表示までバイト列を保ち、検証済みの 16 進 ID は省略せず保持します。`git/parse/` は NUL 区切りのデータを読みます。構造化された出力が不完全ならエラーにします。テキスト差分は読み終えた行までを警告付きで表示できます。

`app/source_view.rs` は差分上の位置を変更後のファイルの位置に変換します。作業ツリーの差分から開き直すときはディスクから読み直します。コミット内のファイルは版が変わらないため再利用できます。挿入した削除行は表示位置にだけ影響します。注釈や折り返しを切り替えてもソース上の位置を保ちます。

## 修正する場所を探す

特に指定がないパスは `src/` からの相対パスです。`app.rs` のような親モジュールで `app/` 配下の子を宣言します。

| 変更する機能 | 最初に読むファイル |
| --- | --- |
| 起動、引数、設定 | `main.rs`、`cli.rs`、`config.rs`、`error.rs` |
| キーとペイン移動 | `tui/keymap.rs`、`tui/keymap/config.rs`、`app/update/navigation.rs` |
| 一覧の選択と文書内の移動 | `app/update/list.rs`、`app/update/document.rs` |
| 配置、描画、色 | `layout.rs`、`tui/render.rs`、`tui/graph.rs`、`tui/highlight.rs` |
| 本文検索とリポジトリ検索 | `app/search.rs`、`app/repository_search.rs` |
| ソース、印、移動履歴 | `app/code_view.rs`、`app/source_view.rs`、`app/semantic_navigation.rs` |
| 読み込みと取り消し | `app/model.rs`、`app/effect.rs`、`app/update.rs` |
| Git 操作 | `git/command.rs`、`git/service.rs`、`git/runner.rs` |
| 言語サーバーとの接続 | `lsp/config.rs`、`lsp/manager.rs`、`lsp/session.rs` |

### 文字入力と描画

ワークスペースのライブラリ `crates/vim-navigation` が回数、文字の指定待ち、借用したテキスト上の移動計算を担当します。`app/vim.rs` はカーソル位置と表示範囲の座標を変換します。ChronoGit はライブラリの編集用 `EditableBuffer` を使いません。ファイルと差分は読み取り専用で、検索欄では `jj` がそのまま入力されます。Vim との比較はライブラリ内の `COMPATIBILITY.md` と `tests/vim_oracle.rs` を参照してください。

描画と状態更新の両方で `layout.rs` を使います。操作中のペイン、表示開始位置、選択行は別々に管理します。Vim の移動と検索は同じ文書の行を参照します。切り詰めを知らせる行にはカーソルを移動できますが、検索からは除外します。検索の一致範囲は UTF-8 のバイト位置です。制御文字の置換や表示範囲に合わせて描画し、強調を消しても確定済みの検索語と位置を保ちます。

### Git とブランチ切り替え

用意されたコマンドに引数を分けて渡し、[読み取り時の保護と上限](/ja/reference/safety-and-limits/)を維持します。`tests/git_service.rs` では読み取り前後の `HEAD`、状態、ファイルのバイト列を比較しています。

Git を通じた書き込みは `app/branches.rs` が扱うブランチ切り替えだけです。処理中は Git の実行枠を 2 つとも確保し、読み取りと重ならないようにします。完了後は設定と要求の識別情報を保ち、リポジトリの状態を初期化して画面を再読み込みします。失敗時は再試行できるように一覧を残します。

### 言語サーバー

`LspManager` はプロファイルと作業場所ごとに接続を再利用します。`lsp/protocol.rs` は JSON-RPC の通信量を制限し、`lsp/position.rs` は UTF-8 のバイト位置を合意した文字単位へ変換します。`lsp/session.rs` は初期化、機能の確認、全文の同期、終了処理を担当します。

取り消しを要求しても、応答が届くことがあります。結果の反映前に要求 ID、パス、文書の版、必要に応じてカーソル位置を照合します。移動先を開くときもシンボリックリンクを拒否する読み取り処理を使い、外部のファイルや仮想的な参照先は通知にとどめます。

### 端末の復元

起動時はリポジトリと設定を検証してから端末を raw モードにします。`tui/terminal.rs` は破棄時とパニック時に端末を復元します。通常終了では言語サーバーの停止を待つ前に復元します。入力、描画、終了処理を変更したら[端末での手動テスト](/ja/developer/terminal-smoke/)を行ってください。
