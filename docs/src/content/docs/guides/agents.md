---
title: Review a coding agent’s edits
description: Follow changes in a second terminal and tell the agent exactly which lines need attention.
tags: [agents, codex, claude, grok]
sidebar:
  order: 7
---

## Review while the agent works

1. Leave the conversation open. In another terminal, open the **same working directory** as the agent. If it uses a separate Git worktree, check its path with `git rev-parse --show-toplevel`.
2. Run `chronogit --view changes`. Select a file and press `Enter` to read its diff. Use `Space v` for surrounding lines.
3. Close the enlarged views with `q` and press `r` to pick up new edits. [Changes](/guides/changes/) includes all unstaged work, including your own edits. For staged work, use `git diff --cached` in a shell. For committed work, press `Space 2`.
4. Return to the conversation with your terminal's window or pane controls. Include the path, line and question, for example “In `Cargo.toml` at line 41, why did the `toml` version change?”

The two terminals share files. Avoid switching branches while the agent is editing. `Q` or `Ctrl-C` exits ChronoGit. Rerun the command to start a new session.

## Ask the agent for a launch command

The optional skill in `integrations/codex/chronogit` prepares a command with the repository path already filled in. You run it in your own interactive terminal. The skill does not launch ChronoGit or send your screen or keystrokes to the agent.

After [installing ChronoGit](/guides/getting-started/), run **one** block from the ChronoGit source root for your installed agent. Check for an existing `chronogit` skill before copying.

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

For a project installation, use the corresponding skills directory under your project root in place of `~`. Restart the agent if needed.

| Agent | Example request |
| --- | --- |
| Codex | `$chronogit Show my unstaged changes` |
| Claude Code or Grok Build | `/chronogit Show my unstaged changes` |

Ask for history or source to get `--view history` or `--view code`. A request to inspect changes grants no permission to modify Git state. If you want a written review in the conversation, ask the agent to read the Git diff directly. ChronoGit has no batch or JSON mode.
