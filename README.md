# Universal Agent Skill Manager

Universal Agent Skill Manager (UASM) is a local-first Windows desktop application for managing reusable skills across multiple AI coding agents.

UASM provides one central skill library, making it easier to discover, organize, import, and distribute skills without manually copying files between agent directories.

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
4. Import an existing skill folder or download a skill archive.
5. Search and organize skills in the central Skill Explorer.
6. Synchronize selected skills with compatible coding agents.

## Importing skills

A skill folder should contain a `SKILL.md` file. UASM reads supported metadata from this file and adds the skill to the central library.

UASM also accepts ZIP archives containing a skill folder or a top-level `SKILL.md` file.

## Synchronizing skills

UASM supports two synchronization methods:

- **Managed copy:** Creates an independent copy in the selected agent directory.
- **Directory junction:** Connects the agent directory to the central copy using a Windows junction.

Existing skill entries are not overwritten automatically. UASM reports duplicate destinations and requires user control before changes are made.

## Privacy and storage

UASM is designed for local use. Skill files and application settings remain on the user's device, and no cloud account is required.
