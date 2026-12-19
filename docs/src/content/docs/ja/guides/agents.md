---
title: エージェントの編集を確認する
description: 別の端末で変更を追いながら、気になる行を特定してエージェントに伝えます。
tags: [エージェント, Codex, Claude, Grok]
sidebar:
  order: 7
---

## 作業中の変更を読む

1. 会話を開いたまま、別の端末でエージェントと**同じ作業ディレクトリ**を開きます。別の Git 作業ツリーを使っている場合は `git rev-parse --show-toplevel` でパスを確認します。
2. `chronogit --view changes` を実行します。ファイルを選んで `Enter` で差分を拡大し、`Space v` で前後の行も読めます。
3. `q` で拡大表示を閉じ、`r` で最新の編集を読み込みます。[Changes](/ja/guides/changes/) には自分の編集を含む未ステージの変更がすべて出ます。ステージ済みならシェルで `git diff --cached` を使い、コミット済みなら `Space 2` で履歴を開きます。
4. 端末のウィンドウやペインを切り替えて会話に戻ります。「`Cargo.toml` の 41 行目で `toml` のバージョンを上げた理由は？」のように、パスと行番号を添えて質問します。

両方の端末が同じファイルを使うため、編集中のブランチ切り替えは避けてください。`Q` または `Ctrl-C` で ChronoGit を終了できます。再度コマンドを実行すると新しいセッションが始まります。

## 起動コマンドを用意してもらう

任意のスキル `integrations/codex/chronogit` を導入すると、エージェントがリポジトリのパスを指定したコマンドを返します。コマンドは自分の端末で実行します。スキルが ChronoGit を起動したり、画面やキー入力をエージェントに送ったりすることはありません。

[ChronoGit をインストール](/ja/guides/getting-started/)したら、ChronoGit のソースのルートで、利用中のエージェントに合う手順を **1 つ**実行します。コピー先に既存の `chronogit` スキルがないか先に確認してください。

```sh title="Codex"
mkdir -p ~/.agents/skills
cp -R integrations/codex/chronogit ~/.agents/skills/
```

```sh title="Claude Code"
mkdir -p ~/.claude/skills
cp -R integrations/codex/chronogit ~/.claude/skills/
```

```sh title="Grok Build"
mkdir -p ~/.grok/skills
cp -R integrations/codex/chronogit ~/.grok/skills/
```

プロジェクト内だけで使うには、`~` の部分を対象プロジェクトのルートに置き換えます。認識されない場合はエージェントを再起動してください。

| エージェント | 依頼の例 |
| --- | --- |
| Codex | `$chronogit 未ステージの変更を開きたい` |
| Claude Code または Grok Build | `/chronogit 未ステージの変更を開きたい` |

履歴を指定すると `--view history`、ソースを指定すると `--view code` のコマンドを受け取れます。閲覧の依頼は Git の状態を変更する許可を含みません。会話の中で文章によるレビューが欲しい場合は、Git の差分を直接読んでもらってください。ChronoGit はバッチ実行や JSON 出力に対応していません。
