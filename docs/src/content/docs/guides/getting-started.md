---
title: Read your first diff
description: Install ChronoGit and use a real commit to find which dependency changed, even in a clean checkout.
tags: [installation, quickstart, history]
sidebar:
  order: 1
---

## Install and open History

Use Linux or macOS, Git on your `PATH`, Rust 1.88 or later with Cargo, and an interactive terminal at least 80 columns wide and 24 rows tall.

```sh
cargo install chronogit --locked
chronogit --version
```

From an existing Git working directory, run the following command. You can also start in a subdirectory.

```sh
chronogit --view history
```

To follow the exact example, use a local copy of ChronoGit. If you need a copy, run these commands in a directory that has no `chronogit` folder yet.

```sh
git clone https://github.com/karanabe/chronogit.git
cd chronogit
chronogit --view history
```

To install from source, run `cargo install --path . --locked` at the root of the ChronoGit checkout.

The default `syntax-highlighting` feature colors source code in files and diffs. Add `--no-default-features` to either install command to skip the syntax engine and its native Oniguruma dependency. Both builds highlight additions, deletions and search matches. Both support [language servers](/reference/lsp/) through `--lsp`.

:::tip[If Changes is empty]
Running `chronogit` without options opens **Changes**. It can be empty when all your work is committed. Press `Space`, release it, then press `2` to open **History**. This guide writes that sequence as `Space 2`.
:::

## Find the dependency update

What changed in the `toml` dependency in commit `a02a8279fa`?

1. In **Commits**, select `a02a8279fa` (`deps: update toml to 1.2.1 and refresh Cargo.lock`). It may already be selected. If newer commits appear above it, move down with `j` or ↓. Move up with `k` or ↑.
2. Look at **Changed files**. Both files have an `M` for modified. The message below explains that two dependencies now share the same version of `winnow`.

Here is a shortened view. Each `>` marks a selection. The highlighted border tells you which list receives the next key.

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

In another repository, pick any commit that modifies a text file. The keys are the same.

## Read the change

1. Press `Enter` on the commit. The middle list takes focus and the bottom pane switches to **Diff**.
2. Press `j` to select `Cargo.toml`, then `Enter` to enlarge its patch. Look for line 41.

```text
   41       -toml = "0.9.8"
         41 +toml = "1.2.1"
```

The left number belongs to the old file, the right number to the new file. The `-` and `+` lines show that **the dependency changed from 0.9.8 to 1.2.1**. You can verify this without checking out the commit.

## Return or exit

Press `q` to close the enlarged diff, then `Ctrl-k` (hold Ctrl and press k) to return to **Commits**. The message reappears. `F1` opens help and uppercase `Q` quits.

Next, learn [how to move between panes](/guides/navigation/) or [read the entire file at that commit](/guides/history/). If the interface never opened, see [startup problems](/troubleshooting/common-problems/).
