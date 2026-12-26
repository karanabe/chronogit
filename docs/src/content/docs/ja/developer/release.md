---
title: リリース手順
description: 対象の版を検証し、依存するライブラリから順に公開して、配布用アーカイブを確認します。
updatedAt: 2026-12-26
tags: [リリース, パッケージ, チェックリスト]
sidebar:
  order: 3
---

## 公開するパッケージを決める

- **ChronoGit だけを更新する場合**は、必要な版の `chronogit-core` と `vim-navigation` が crates.io にあれば、ライブラリの公開手順を省略します。
- **ライブラリを変更した場合**は、新しいバージョンを付けます。ChronoGit 側の依存バージョンも、必要な API を含む最初の版に更新します。ワークスペース用の相対 `path` は残します。

手元のビルドでは相対パスのライブラリを使います。配布パッケージでは crates.io から依存関係を解決するため、ライブラリが取得可能になってからアプリのパッケージを検証します。

公開、タグ作成、配布物の作成に進む前に、各パッケージの公開権限と未使用のバージョンを確認します。マニフェスト、ロックファイル、変更履歴、予定するタグを揃え、Linux と macOS の両方で[端末の手動テスト](/ja/developer/terminal-smoke/)を完了してください。必要な確認が残っている場合は公開を止めます。

## 手元でリリース対象を検証する

リリース対象のコミットを未変更の状態で用意し、Rust 1.88 以降、Cargo Audit、ドキュメントのビルド環境を揃えます。ワークスペースのルートで実行します。

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --tests --benches -- -D warnings
cargo test --workspace --all-features
cargo build --workspace --release --locked
cargo install --path . --locked
cargo audit
cargo tree --duplicates
pnpm --dir docs install --frozen-lockfile
pnpm --dir docs test
pnpm --dir docs build
```

ドキュメントの公開前に、`docs/dist/robots.txt` が `https://chronogit.foundation2.dev/sitemap-index.xml` を指していることを確認します。索引に記載されたサイトマップを開き、英語版と日本語版の各ページが相互にリンクされていることを確認してください。

生成されたドキュメント、依存関係の指摘、公開対象の差分を確認します。保守状況の警告と脆弱性は区別して記録し、更新できるかを調べます。各パッケージの一覧に個人のパス、認証情報、無関係なファイル、内部メモが含まれていないかも確認してください。

## 依存する順に公開する

:::caution[公開した版は再利用できません]
公開コマンドを実行するのは権限を持つメンテナーだけです。crates.io のアカウント、パッケージ名、バージョンを確認し、同じコミットでファイル一覧と公開のドライランの結果を確認してください。
:::

### chronogit-core を変更した場合

`cargo package -p chronogit-core --locked` で単体のパッケージを検証します。
アプリのリリース検証では、必要な版の Core が crates.io で取得可能になってから
CI のローカルパッチを外して確認します。

### vim-navigation を変更した場合

```sh
cargo package -p vim-navigation --list
cargo package -p vim-navigation --locked
cargo publish -p vim-navigation --dry-run --locked
```

含めるのはライブラリ本体、互換性と Vim との比較テスト、ベンチマーク、README、互換性の仕様、ライセンス、Cargo のメタデータです。検証を通過したら `cargo publish -p vim-navigation --locked` で公開し、crates.io から新しい版を取得できるまで待ちます。

### アプリケーション

```sh
cargo package -p chronogit --list
cargo package -p chronogit --locked
cargo publish -p chronogit --dry-run --locked
```

含めるのはアプリとテストのソース、設定例、README、変更履歴、ライセンス、Cargo のメタデータです。ドキュメントサイト、ワークフロー、エージェント連携、開発参加者向けのファイルは除外します。手元のテストが通っても依存関係を解決できなければ公開を止めます。

アプリの検証を通過したら `cargo publish -p chronogit --locked` で公開します。

## 配布用アーカイブを作成して検証する

対象の OS 上で、Cargo 標準の出力先を使ってビルドします。例は `x86_64-unknown-linux-gnu` 用です。macOS では `release_target` を環境に合わせて `aarch64-apple-darwin` または `x86_64-apple-darwin` に変更します。版を確認し、同名のアーカイブが残っていない場所で実行してください。

```sh
cargo build -p chronogit --release --locked
release_version=$(target/release/chronogit --version | cut -d ' ' -f 2)
release_target=x86_64-unknown-linux-gnu
release_name="chronogit-${release_version}-${release_target}"
release_stage=$(mktemp -d)

mkdir -p "${release_stage}/${release_name}"
cp target/release/chronogit "${release_stage}/${release_name}/chronogit"
cp README.md CHANGELOG.md LICENSE-APACHE LICENSE-MIT \
  "${release_stage}/${release_name}/"
tar -C "${release_stage}" -czf "${release_name}.tar.gz" "${release_name}"
```

同じシェルで中身を一覧にし、実行ファイル、README、変更履歴、2 つのライセンスだけが含まれることを確認します。

```sh
tar -tzf "${release_name}.tar.gz"
```

**Linux** では次のコマンドでチェックサムを作成し、照合します。

```sh
sha256sum "${release_name}.tar.gz" > "${release_name}.tar.gz.sha256"
sha256sum -c "${release_name}.tar.gz.sha256"
```

**macOS** ではこちらを使います。

```sh
shasum -a 256 "${release_name}.tar.gz" > "${release_name}.tar.gz.sha256"
shasum -a 256 -c "${release_name}.tar.gz.sha256"
```

検証後に削除するのは、今回 `release_stage` に作成した一時ディレクトリだけです。タグの作成やアップロードは別の作業です。
