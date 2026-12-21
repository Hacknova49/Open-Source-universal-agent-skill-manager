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
- Cline
- Continue
- Goose

## Getting started

1. Open Universal Agent Skill Manager.
2. Choose a central directory where UASM will store your skills.
3. Review the detected coding agents and configure any skill directories that need manual selection.
4. Import a skill folder, preview a GitHub repository, or provide a ZIP archive URL.
5. Review the static inspection findings before installing a staged skill.
6. Search, organize, synchronize, export, and invoke skills from the Skill Explorer.

## Importing skills

A skill folder must contain a `SKILL.md` file. UASM reads its supported metadata and inspects the skill locally before installation.

Public GitHub repository and ZIP imports are staged for review before installation. ZIP archives must be provided through HTTPS and are subject to size and file-count limits.

Select **Export ZIP** on a skill card to create a ZIP archive of its files at a location you choose.

## Synchronizing skills

UASM supports two synchronization methods:

- **Managed copy:** Creates an independent copy in the selected agent directory.
- **Directory symbolic link:** Connects the agent directory to the central copy. Windows may require Developer Mode or elevated permissions.

UASM will not take over a skill directory it does not manage. When a managed copy is synchronized again, UASM updates it only if the installed copy is unchanged; it keeps a recovery backup first. Local edits are preserved and block automatic updates or removal. Managed integrations can be removed from the Capability Explorer. Uninstall integrations before changing an agent's configured directory or relocating central storage.

## Invocation and shortcuts

The global launcher opens with its configured keyboard shortcut (default: `Ctrl+Shift+Space`). A skill can also be assigned its own shortcut.

When a skill is invoked, UASM prepares a prompt that references the skill instructions and copies it to the clipboard. The user reviews and pastes the prompt into the selected coding agent; UASM does not send prompts or claim that an agent has loaded a skill.

## Skill sources and security inspection

UASM includes a small catalog of public skill directories and supports custom sources. Static inspection flags selected patterns related to prompt injection, credentials, shell commands, network access, and executable files. Findings can include false positives; a clean report is not a guarantee of safety. UASM does not execute skill files or audit dependencies against a vulnerability database.

## MCP configuration and capabilities

UASM can inspect and edit supported JSON MCP configuration files. Before an edit, it creates a local backup. UASM does not start MCP servers, verify connections, or manage credentials; existing configuration values are preserved but not displayed.

The capability matrix distinguishes skills available in central storage from skill directories detected in an agent's configured path. Directory presence does not verify runtime support.

## Privacy and storage

UASM is designed for local use. Skill files and application settings remain on the user's device, and no cloud account is required.
