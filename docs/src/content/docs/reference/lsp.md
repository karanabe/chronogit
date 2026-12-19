---
title: Language server setup
description: Enable symbol, hover and definition lookups for a trusted project or configure a new language.
tags: [LSP, configuration, code]
sidebar:
  order: 4
---

Language servers are optional external programs. ChronoGit does not install them. Enable one only for a project you trust. A server may run project tools, fetch dependencies or write build files. See [safety and limits](/reference/safety-and-limits/).

## Enable a built-in profile

For Rust, install rust-analyzer separately and make sure it is on `PATH`. From a trusted Rust repository, run these commands.

```sh
rust-analyzer --version
chronogit --view code --lsp rust-analyzer
```

Open a `.rs` file. In the code, use `Space s` for symbols or `K` on a name for hover information. ChronoGit starts the server on the first request. If it is indexing, wait and try again. See [following a definition](/guides/code-viewer/).

| Profile | Files | Command |
| --- | --- | --- |
| `rust-analyzer` | `.rs` | `rust-analyzer` |
| `jdtls` | `.java` | `jdtls` |
| `pyright` | `.py`, `.pyi` | `pyright-langserver --stdio` |
| `basedpyright` | `.py`, `.pyi` | `basedpyright-langserver --stdio` |
| `pylsp` | `.py`, `.pyi` | `pylsp` |

The `jdtls` wrapper needs Java 21 or later. ChronoGit supplies separate temporary configuration and data directories for each process outside the repository.

Repeat `--lsp` for different languages, for example `chronogit --view code --lsp rust-analyzer --lsp pyright`. Choose **one** Python server. If multiple enabled profiles match an extension, the request fails with an ambiguity notice.

## Add or override a profile

Built-in profiles work without a configuration file. To add Go, install `gopls` and put this table in your [user configuration directory](/reference/cli/#configuration-files).

```toml title="lsp.toml"
[servers.gopls]
language_id = "go"
extensions = ["go"]
command = ["gopls"]
root_markers = ["go.mod", "go.work"]
```

Start with `chronogit --view code --lsp gopls`. The first element of `command` is the executable and the remaining elements are arguments. Use an absolute executable path if necessary. To replace a built-in profile, copy its entire table from `config/lsp.toml`, uncomment it and adjust the command.

ChronoGit reads the user file or `--lsp-config PATH` only when you enable a profile. It never discovers server commands from the repository. The closest ancestor containing a root marker becomes the workspace. The repository root is the fallback.

## Documents and navigation targets

ChronoGit sends only complete UTF-8 documents. Position-based lookups require working-tree Code content. A symbol request can also use the file as it was in a selected commit.

| Keys in Code | Request |
| --- | --- |
| `K` | Hover information |
| `gd` / `gi` | Definition / implementation |
| `gy` / `gD` | Type definition / declaration |
| `Space s` | Document symbols |

Results depend on server capabilities. Only local `file:` targets inside the repository open. External libraries and virtual locations such as `jdt:` produce a notice. `Ctrl-o` returns to the previous location.
