# Universal Agent Skill Manager

Universal Agent Skill Manager (UASM) is a local-first Windows desktop application for managing reusable skills across multiple AI coding agents.

UASM provides one central skill library, making it easier to discover, organize, import, export, and distribute skills without manually copying files between agent directories.

## Supported agents

UASM can detect and configure the following coding agents on Windows:

- OpenAI Codex
- Claude Code
- Cursor
- Windsurf
- Gemini CLI
- GitHub Copilot
- Cline
- Continue
- Goose

An agent counts as installed when UASM finds its command, application, or editor extension. GitHub Copilot is built into VS Code, so it counts when VS Code is installed and `~/.copilot` exists. Settings folders left behind by an uninstalled agent are ignored. If the result is wrong, use **Mark as installed** or **Hide** in **Coding Agents**.

You can also register another coding agent by selecting its skill directory. UASM can manage integrations in that directory, but custom agents do not have a verified native invocation adapter; the launcher uses the same review-and-paste prompt flow. Remove a registered agent from its card in **Coding Agents**; its files are left unchanged.

## Getting started

1. Open Universal Agent Skill Manager.
2. Choose a folder for your skill library. UASM keeps the main copy of every skill there.
3. Optionally, give individual agents a different directory from **Coding Agents**.
4. Import a skill folder or ZIP file, preview a GitHub repository, or provide a ZIP archive URL.
5. Review the static inspection findings before installing a staged skill, then choose the agents that should receive it.
6. Search, organize, synchronize, export, and invoke skills from the Skill Explorer.

## Importing skills

A skill folder must contain a `SKILL.md` file. UASM reads its supported metadata and inspects the skill locally before installation.

The Skill Explorer supports search across names, descriptions, authors, declared compatibility, and dependencies; category and name/version sorting; and grid or list layouts. Use **View metadata** to review the skill's author, version, category, source, declared compatibility, dependencies, inspection status, and central path. Metadata not declared by a skill is shown as unspecified.

GitHub repository and ZIP imports are staged for review before installation. A GitHub link to a branch or folder (`/tree/branch/folder`) previews only that part of the repository. ZIP archives can be selected locally or downloaded from HTTPS URLs and are subject to compressed-size, extracted-size, per-file, and file-count limits. Remote hosts and redirect destinations are checked against private and local network addresses.

Private GitHub repositories can be previewed by saving a personal access token with read-only repository contents access in the operating system credential store from the **Your sources** panel. UASM does not write the token to its settings or MCP configuration files; remove it from the same panel when it is no longer needed.

When central skill storage is configured, UASM watches it for external file changes and refreshes the displayed library automatically.

Use **Edit category** on a skill card to assign a custom category without changing the skill files. Select **Export ZIP** to export one skill, or select multiple skills in the Skill Explorer and export them together. Collection archives include a metadata manifest.

## Global and custom skill directories

By default, every agent uses its own folder (such as `~/.claude/skills`), where it discovers skills automatically. After installing a skill, UASM offers to synchronize it to your agents. In **Coding Agents** you can choose a custom directory for an agent, or set it to the global directory, which is the library itself.

This setting controls where UASM looks and which path its prompts reference. It does not change the agent's own configuration, and most agents do not search the global directory by themselves. Earlier versions set every agent to the global directory; those libraries keep that setting, and the dashboard offers to switch the agents to their own folders.

If the library cannot be found, for example because its drive is disconnected, UASM shows where it expected the library and lets you try again.

## Synchronizing skills

UASM supports two synchronization methods:

- **Managed copy:** Creates an independent copy in the selected agent directory.
- **Directory symbolic link:** Connects the agent directory to the central copy. Windows may require Developer Mode or elevated permissions.

UASM will not take over a skill directory it does not manage. When a managed copy is synchronized again, UASM updates it only if the installed copy is unchanged; it keeps a recovery backup first. Local edits are preserved and block automatic updates or removal. Managed integrations can be removed from the Capability Explorer. Uninstall integrations before changing an agent's configured directory or relocating central storage.

## Invocation and shortcuts

The global launcher opens with its configured keyboard shortcut (default: `Ctrl+Shift+Space`). Choose a default target agent and override it for individual skills; skills can also be assigned their own shortcuts. Shortcuts must include Ctrl, Alt, or the Windows key, except for function keys.

When a skill is invoked, UASM prepares a prompt that references the skill instructions and copies it to the clipboard. The user reviews and pastes the prompt into the selected coding agent; UASM does not send prompts or claim that an agent has loaded a skill.

## Skill sources and security inspection

UASM includes a small catalog of public skill directories and supports custom sources. Static inspection flags selected patterns related to prompt injection, credentials, shell commands, destructive or hidden code, network access, scripts, and programs. A skill that contains scripts is never reported as low risk, and neither is one whose dependencies could not be checked. When dependencies are found in npm, Python requirements, or Rust manifests, UASM queries the public OSV vulnerability service. Network or version metadata limitations are reported honestly. Findings can include false positives; a clean report is not a guarantee of safety. UASM does not execute skill files.

## MCP configuration and capabilities

UASM can inspect and edit supported JSON and TOML MCP configuration files. Before an edit, it creates a local backup next to the file and keeps the five newest, because backups can contain secrets from the configuration. UASM displays duplicate names, explicit permission hints, compatible-agent inference, and whether OS credential storage contains a server secret. It does not claim a connection or tool list has been runtime-verified. Removing a server also deletes its stored secret.

To give a server a secret, enter the environment variable it reads (such as `GITHUB_TOKEN`) and the value. The value is stored in the operating system credential store and is never written into the MCP configuration file. Instead, the configuration starts the server through UASM, which reads the secret and passes it to the server in that variable. The UASM window does not need to be open, but UASM must stay installed in the same place. Removing the credential restores the original command. Servers that connect to a URL are not supported.

The capability matrix distinguishes enabled UASM integrations, installed but unmanaged folders, central-only skills, and broken managed destinations. Directory presence does not verify runtime support.

## Privacy and storage

UASM is designed for local use. Skill files and application settings remain on the user's device, and no cloud account is required.

## Development

Install [Node.js](https://nodejs.org/) and [Rust](https://rustup.rs/), then run `npm install`.

- `npm run tauri dev` starts the app.
- `npm test` runs the interface tests, and `cargo test` in `src-tauri` runs the backend tests.
- `npm run tauri build` creates an installer.

The interface keeps its state in `src/hooks`, with one component per view and dialog in `src/components`. The backend has one module per area in `src-tauri/src`.
