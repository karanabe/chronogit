---
title: Command line and settings
description: Choose a repository and opening view, locate configuration files, and set the scroll margin.
tags: [CLI, configuration, reference]
sidebar:
  order: 2
---

```text
chronogit [OPTIONS] [PATH]
```

`PATH` defaults to the current directory. Pass a working-tree root or any directory inside it. ChronoGit shows the entire repository, even from a subdirectory. Bare repositories have no working tree and cannot be opened.

## Options

| Option | Effect |
| --- | --- |
| `--view VIEW` | Start in `changes` (default), `history`, `graph` or `code` |
| `--scrolloff LINES` | Override the scroll margin for this run |
| `--config PATH` | Read display settings from this file |
| `--keymap PATH` | Read [key bindings](/reference/keymap/) from this file |
| `--lsp PROFILE` | Enable a [trusted language server](/reference/lsp/). Repeat for multiple languages. Disabled by default. |
| `--lsp-config PATH` | Select the profile file to read when `--lsp` is present |
| `-h` / `--help` | Print short / detailed help |
| `-V` / `--version` | Print the version |

From the ChronoGit source root, run any one of these commands.

```sh
chronogit
chronogit --view history --scrolloff 3
chronogit src --view graph
chronogit --view code --keymap ./config/keymap.conf
```

## Configuration files

ChronoGit looks under `$XDG_CONFIG_HOME/chronogit/`, normally `~/.config/chronogit/`.

| File | Contents |
| --- | --- |
| `config.toml` | Display settings |
| `keymap.conf` | Actions and keys |
| `lsp.toml` | Language server profiles, read only with `--lsp` |

An explicit file path replaces the corresponding default path. Missing default files use built-in values. Missing explicit files or invalid settings fail at startup when read. The source tree has examples in `config/`.

## Display settings

```toml title="config.toml"
scrolloff = 2
```

This nonnegative integer keeps context rows above and below the cursor in lists and text. The default is two rows. Short panes and file boundaries reduce the margin as needed. `--scrolloff 0` disables it. Precedence is command line, then file, then built-in default.

## Startup and exit

Help and version work without a terminal. Interactive use needs both standard input and standard output connected to a terminal. ChronoGit discovers the repository and loads settings before checking this.

Help, version, `Q` and `Ctrl-C` exit successfully. Startup failures return a nonzero status. Check standard error for the cause. After startup, recoverable errors appear in the pane or footer. See [common problems](/troubleshooting/common-problems/).
