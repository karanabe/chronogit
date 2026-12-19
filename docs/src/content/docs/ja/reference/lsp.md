---
title: 言語サーバーの設定
description: 信頼できるプロジェクトで関数や型の一覧、カーソル位置の解説、定義への移動を有効にします。
tags: [LSP, 設定, コード]
sidebar:
  order: 4
---

言語サーバーは別途インストールする外部プログラムです。プロジェクト内のツールの実行、依存関係の取得、ビルド成果物の書き込みを行う場合があります。[安全性と上限](/ja/reference/safety-and-limits/)を確認し、信頼できるプロジェクトでだけ有効にしてください。

## 組み込みのプロファイルを使う

Rust の場合は rust-analyzer を別途インストールし、`PATH` から実行できるようにします。信頼できる Rust リポジトリ内で次のコマンドを実行します。

```sh
rust-analyzer --version
chronogit --view code --lsp rust-analyzer
```

`.rs` ファイルを開き、本文で `Space s` を押すと関数や型の一覧を取得できます。名前の上で `K` を押すと解説が開きます。最初の要求でサーバーが起動します。解析中で結果が出ない場合は、少し待って再度試してください。[定義をたどる手順](/ja/guides/code-viewer/)も参照できます。

| プロファイル | 拡張子 | 起動コマンド |
| --- | --- | --- |
| `rust-analyzer` | `.rs` | `rust-analyzer` |
| `jdtls` | `.java` | `jdtls` |
| `pyright` | `.py`, `.pyi` | `pyright-langserver --stdio` |
| `basedpyright` | `.py`, `.pyi` | `basedpyright-langserver --stdio` |
| `pylsp` | `.py`, `.pyi` | `pylsp` |

`jdtls` の実行には Java 21 以降が必要です。ChronoGit はプロセスごとに、設定とデータの一時ディレクトリをリポジトリの外に用意します。

複数の言語を使う場合は `chronogit --view code --lsp rust-analyzer --lsp pyright` のように `--lsp` を繰り返します。Python 用は **1 つ**選んでください。複数のプロファイルが同じ拡張子に一致すると、要求時にサーバーを選べない旨が表示されます。

## プロファイルを追加・変更する

組み込みのプロファイルは設定ファイルなしで使えます。たとえば Go を追加するには、`gopls` をインストールし、[ユーザー設定ディレクトリ](/ja/reference/cli/#設定ファイルの場所)の `lsp.toml` に次の内容を記述します。

```toml title="lsp.toml"
[servers.gopls]
language_id = "go"
extensions = ["go"]
command = ["gopls"]
root_markers = ["go.mod", "go.work"]
```

`chronogit --view code --lsp gopls` で起動します。`command` の先頭が実行ファイルで、残りの要素が引数です。必要なら実行ファイルを絶対パスで指定します。組み込み設定の変更には、ソースの `config/lsp.toml` から該当する設定一式をコピーし、コメントを外してコマンドを書き換えます。

ユーザー設定や `--lsp-config PATH` のファイルは、プロファイルを有効にしたときだけ読み込みます。リポジトリ内のサーバー設定を自動で探すことはありません。`root_markers` のいずれかがある最寄りの親ディレクトリを作業場所とし、見つからなければリポジトリのルートを使います。

## サーバーに渡す内容と移動先

サーバーに渡すのは全文を読み込めた UTF-8 ファイルです。カーソル位置を使う操作は Code で開いた作業ツリーのファイルが対象です。関数や型の一覧は、選択中のコミットに含まれるファイルからも取得できます。

| Code で押すキー | 取得する情報 |
| --- | --- |
| `K` | カーソル位置の解説 |
| `gd` / `gi` | 定義 / 実装 |
| `gy` / `gD` | 型定義 / 宣言 |
| `Space s` | ファイル内の関数や型などの一覧 |

利用できる操作はサーバーによって異なります。移動できるのはリポジトリ内の `file:` の参照先だけです。外部ライブラリや `jdt:` などの仮想的な参照先は通知に表示されます。`Ctrl-o` で元の場所に戻れます。
