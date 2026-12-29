---
title: はじめての差分確認
description: ChronoGit をインストールし、実際のコミットから依存ライブラリのバージョンがどう変わったかを読み取ります。
tags: [インストール, 入門, 履歴]
sidebar:
  order: 1
---

## インストールして履歴を開く

Linux または macOS で、Git と Rust 1.88 以降（Cargo を含む）を使います。端末で `git` が実行できることを確認し、端末を 80 列 × 24 行以上に広げてください。

```sh
cargo install chronogit --locked
chronogit --version
```

手元の Git リポジトリで次のコマンドを実行します。リポジトリ内のサブディレクトリからでも起動できます。

```sh
chronogit --view history
```

このページと同じ履歴を見たい場合は、ChronoGit 自身のリポジトリを使います。手元にない場合は、`chronogit` というフォルダがまだない場所で次のコマンドを実行してください。

```sh
git clone https://github.com/karanabe/chronogit.git
cd chronogit
chronogit --view history
```

ソースからインストールする場合は、ChronoGit のルートで `cargo install --path . --locked` を実行します。

既定では `syntax-highlighting` 機能が有効で、ファイルや差分のコードを構文に応じて色分けします。構文ハイライトとネイティブライブラリの Oniguruma を省くには、上記のどちらかのインストールコマンドに `--no-default-features` を追加してください。どちらの構成でも追加行・削除行や検索結果は強調表示され、`--lsp` で[言語サーバー](/ja/reference/lsp/)を利用できます。

:::tip[Changes が空のとき]
`chronogit` だけで起動すると **Changes** が開きます。変更がすべてコミット済みなら、ここは空です。`Space` を押して離し、続けて `2` を押すと **History** に移ります。以降、この押し方を `Space 2` と書きます。
:::

## 更新したコミットを見つける

コミット `a02a8279fa` で、ChronoGit が使う `toml` のバージョンはどう変わったのでしょうか。

1. 上段の **Commits** で `a02a8279fa`（`deps: update toml to 1.2.1 and refresh Cargo.lock`）を選びます。すでに選ばれていればそのままで構いません。下へ進むには `j`、上へ戻るには `k` を使います。上下の矢印キーでも移動できます。
2. 中段の **Changed files** に `M` の付いたファイルが 2 つ並びます。`M` は既存ファイルの変更を表します。下段のメッセージから、2 つのライブラリが同じ版の `winnow` を使うようになったと分かります。

画面を一部省略して示します。`>` は各一覧の選択行です。枠が強調されている一覧が、次にキーを押したときに動きます。

```text
+ Commits -----------------+
|> a02a8279fa  deps: ...   |
|  b14fb8681a  docs: ...   |
+ Changed files -----------+
|> M Cargo.lock            |
|  M Cargo.toml            |
+ Commit message ----------+
| deps: update toml to ... |
| ...                      |
| share winnow 1.0.4. ...  |
+--------------------------+
```

新しいコミットが増えると、例のコミットは一覧の下に移ります。別のリポジトリで試す場合は、テキストファイルを変更したコミットを選んでください。

## 変更前と変更後を読み取る

1. コミット上で `Enter` を押します。操作対象が中段に移り、下段が **Diff** に変わります。
2. `j` で `Cargo.toml` を選び、もう一度 `Enter` を押して差分を拡大します。41 行目に注目してください。

```text
   41       -toml = "0.9.8"
         41 +toml = "1.2.1"
```

左の数字は変更前の行番号、右は変更後の行番号です。`-` の行を削除し、`+` の行を追加したので、**0.9.8 から 1.2.1 に更新された**と分かります。過去のコミットにチェックアウトする必要はありません。

## 一覧に戻る、終了する

`q` で拡大表示を閉じ、`Ctrl-k`（Ctrl を押しながら k）で **Commits** に戻ります。下段にメッセージが再び表示されます。`F1` でヘルプを開き、大文字の `Q` で終了できます。

続いて[画面の移動方法](/ja/guides/navigation/)や[コミット時点のファイル全文の開き方](/ja/guides/history/)を試せます。起動できない場合は[トラブルシューティング](/ja/troubleshooting/common-problems/)をご覧ください。
