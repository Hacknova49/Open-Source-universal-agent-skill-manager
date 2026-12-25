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
- OpenCode
- Antigravity
- Qwen Code
- Kiro
- TRAE
- Roo Code
- Kilo Code
- Factory Droid
- OpenClaw
- Augment
- Junie
- CodeBuddy
- iFlow CLI
- Grok Build CLI
- Amp

An agent counts as installed when UASM finds its command, application, or editor extension. GitHub Copilot is built into VS Code, so it counts when VS Code is installed and `~/.copilot` exists. Settings folders left behind by an uninstalled agent are ignored. If the result is wrong, use **Mark as installed** or **Hide** in **Coding Agents**.

You can also register another coding agent by selecting its skill directory. UASM can manage integrations in that directory, but custom agents do not have a verified native invocation adapter; the launcher uses the same review-and-paste prompt flow. Remove a registered agent from its card in **Coding Agents**; its files are left unchanged.

## Getting started

1. Open Universal Agent Skill Manager.
2. Choose a folder for your skill library, the global directory. UASM finds the installed agents, moves their skills there, and connects them. Nothing else is needed.
3. Optionally, disconnect individual agents or give them a different directory from **Coding Agents**.
4. Import a skill folder or ZIP file, preview a GitHub repository, or provide a ZIP archive URL.
5. Review the static inspection findings before installing a staged skill, then choose the agents that should receive it.
6. Search, organize, synchronize, export, and invoke skills from the Skill Explorer.

## Importing skills

A skill folder must contain a `SKILL.md` file. UASM reads its supported metadata and inspects the skill locally before installation.

The Skill Explorer supports search across names, descriptions, authors, declared compatibility, and dependencies; category and name/version sorting; and grid or list layouts. Use **View metadata** to review the skill's author, version, category, source, declared compatibility, dependencies, inspection status, and central path. Metadata not declared by a skill is shown as unspecified.

GitHub repository and ZIP imports are staged for review before installation. A GitHub link to a branch or folder (`/tree/branch/folder`) previews only that part of the repository. ZIP archives can be selected locally or downloaded from HTTPS URLs and are subject to compressed-size, extracted-size, per-file, and file-count limits. Remote hosts and redirect destinations are checked against private and local network addresses.

Private GitHub repositories can be previewed by saving a personal access token with read-only repository contents access in the operating system credential store from the **Your sources** panel. UASM does not write the token to its settings or MCP configuration files; remove it from the same panel when it is no longer needed.

When central skill storage is configured, UASM watches it for external file changes and refreshes the displayed library automatically.

Use **Edit category** on a skill card to assign a custom category without changing the skill files. Use **Tags** to give a skill your own tags, and search for `#tag` to list the skills that have it. Select **Export ZIP** to export one skill, or select multiple skills in the Skill Explorer and export them together. Collection archives include a metadata manifest.

Press `Ctrl+K` anywhere in the window to jump to a page, a skill, or an action by typing part of its name. The dashboard lists the most recent changes UASM made; this log stays on your computer.

## Marketplace

**Sources** searches the public [skills.sh](https://skills.sh) directory. Choosing a result downloads its GitHub repository, inspects only that skill, and shows the findings before you install it. Read its `SKILL.md` first with **Read SKILL.md**; it is shown as plain text. Results that are not in a GitHub repository are left out.

## Updating skills

UASM remembers the repository, branch, and folder of every skill installed from GitHub or the marketplace. **Check for updates** in the Skill Explorer downloads each repository once and shows, for each skill that changed, which files differ and what the inspection finds in the new version. Nothing is replaced until you choose **Update**. The replaced version is kept in `Backups`, and connected agents get the new one at once.

If you edited a skill, UASM says so and asks before replacing your edits. Edited and high-risk skills are not part of the combined update. Skills that were already in the library have no known source; install the same skill again from GitHub, and if it is identical, UASM only records where it came from.

## Presets

A preset is a named group of skills. Select skills in the Skill Explorer and use **Save as preset**, or create one in **Presets**. For each connected agent you can turn a preset on, turn it off, or use only that preset, which turns every other skill off for the agent. A preset copies nothing: it changes which library skills the agent's folder shows.

## Skill health and editing

**Health** checks your library on this computer; the report sends nothing anywhere.

- **Context cost:** an agent reads the name and description of every skill that is turned on with each message. Health estimates this cost for each connected agent, ranks the heaviest skills, and lets you turn a skill off for that agent. Token counts are estimates and are marked with "~".
- **Duplicates and overlap:** it finds skills with the same files, skills with the same name, and skills that seem to do the same job, with the words they share. This is only advice; nothing is removed until you choose **Remove**.
- **Quality:** each skill gets a score from 0 to 100 and a list of what to improve, such as a missing description, very long instructions, or links to files that do not exist. The score checks how `SKILL.md` is written. It does not prove that the skill works.

**+ New skill** creates a skill from a short form and opens it for editing. **Edit** changes a skill's `SKILL.md` in the app. Each save keeps the old version in `Backups`, inspects the skill again, and gives the new version to connected agents. If another program changed the file after you opened it, UASM does not overwrite it. Files over 1 MB must be edited in another program.

## Project skills

Skills can also live inside a code project, for example in `.claude/skills` or `.agents/skills`, where Git shares them with your team. Add a project folder in **Projects** to manage them next to your library. Forgetting a project only takes it off the list.

- UASM compares each project skill with your library: the same, different, or only in the project. Line endings changed by Git do not count as a difference.
- **Add skills** puts real copies into the project folders you choose, never links, so they can be committed. A skill that is already there is not replaced.
- **Compare** shows which files differ and what the inspection finds. Then use the library version in the project, or save the project version to the library. Replaced and removed versions are kept in the library's `Backups`.
- UASM writes only to skill folders of known agents and to the team list, and it does not follow links in a project.

**Team list** creates `uasm-skills.json` in the project, with each skill's name, folders, and GitHub source. On another computer, **Install missing skills** copies the ones your library has, and previews the others from GitHub one at a time. Nothing from GitHub is installed before you review it.

**Suggestions** looks at known files in the project's top folder, such as `package.json` or `Cargo.toml`, and shows library skills that fit. Nothing about the project is sent anywhere; when you click a search word, only that word is sent to skills.sh.

## Git backup and several computers

UASM can back up your library to your own private Git repository and keep several computers in step.

1. Install [Git](https://git-scm.com) and create an empty, **private** repository, without a README file.
2. Open **Git Backup**, paste its HTTPS or SSH address, and choose **Connect and synchronize**.
3. Use the same address on your other computers. Their libraries are put together with the backup.

Synchronize by hand, or turn on automatic synchronization (every 15 minutes while UASM runs).

- **Sign-in:** Git uses its own credential manager or your SSH key. UASM never asks for a password or token and refuses addresses that contain one.
- **What is uploaded:** everything inside your skills, plus categories, tags, presets and update sources. Skills that seem to contain keys or passwords wait for your approval. This check cannot find every secret.
- **Conflicts:** if a skill was changed on two computers, your version stays until you choose to keep yours, use the other one, or keep both.
- **Safety:** skills from the backup are inspected, and new high-risk ones wait for your approval. Replaced and deleted versions are kept in the library's `Backups` folder.
- **History:** restore one skill or the whole library from one of the last 30 backups. Restoring never deletes skills.
- **Limits:** skills over 50 MB or 2,000 files, or with links inside, are skipped and named.

## The global directory

Agents only search their own skill folder (such as `~/.claude/skills`), so skills end up copied into every agent. Connecting an agent to the global directory ends that:

- The agent's skills move into the library. A skill that is already there is replaced, the replaced version is kept in `Backups`, and identical copies are merged.
- The library gets a folder for each connected agent, `Agents/<agent>`, and the agent's own skill folder becomes a link to it (a junction on Windows, which needs no administrator rights or Developer Mode). The agent keeps looking where it always looked.
- In that folder each skill is a normal folder whose files are hard links to the library's files. A skill is stored once however many agents use it, and no agent mistakes it for a link; several agents skip linked skill folders. You can switch an agent to folder links in **Coding Agents**.

This happens automatically when you choose the library folder for the first time. An agent installed later is connected within about ten minutes, or at the next start. Skills in the shared `~/.agents/skills` folder, which several agents read, also move into the library, once every installed agent is connected. The originals are kept in `Backups`. An agent you disconnect, or give its own directory, stays that way. Libraries from earlier versions keep automatic connection off until you turn it on in **Settings**.

To connect agents yourself, use **Connect to global directory** on the dashboard or in **Coding Agents**. UASM first shows what it found for each agent: new skills, copies the library already has, and skills that replace the library's version. You choose whether to copy the agents' skills, whether every agent gets every skill, and whether to keep a backup of the original folders.

After that, UASM keeps connected agents in step with the library while it runs, also from the tray. It can start hidden in the tray when you sign in: this is offered on the setup screen and in **Settings**, and Task Manager's **Startup apps** can switch it off as well. While it runs:

- A skill added to the library appears for every connected agent. A removed skill disappears.
- A skill that an agent or installer writes into the agent's folder moves into the library and reaches the other agents.
- UASM notices these changes as they happen, also when an agent writes through its own, linked folder, and checks again every ten minutes in case a change was missed.
- An edit to a skill in one place is the same edit everywhere. If an editor replaced the file instead of changing it, UASM shares the new version within a few seconds.
- Deleting a skill from an agent's folder turns it off for that agent only. Turn skills on and off per agent in **Capabilities**.
- A link that an agent's update removed is made again, and a folder that replaced it is merged.

**Disconnect** gives an agent a normal folder again, with its own copy of each skill it used. The library keeps every skill.

Limits: if the library's drive does not support hard links, skills are placed as copies; **Coding Agents** then says so, and the copies are counted in the storage used. The library must be on a local drive, because an agent's folder cannot be linked to a network drive, and a cloud-synced folder such as OneDrive does not sync links. Files that an agent keeps in its skill folder for itself, such as Codex's `.system` folder, stay in that agent's folder inside the library and are not shared. Whether an agent follows a linked skill folder depends on the agent and its version; if an agent stops finding skills, disconnect it.

Without a connection, an agent uses its own folder, or a custom directory chosen in **Coding Agents**, and you synchronize skills to it one by one. Earlier versions could set an agent to the global directory without connecting it; such an agent does not find skills by itself, and the dashboard offers to connect it.

If the library cannot be found, for example because its drive is disconnected, UASM shows where it expected the library and lets you try again.

## Synchronizing skills

UASM supports two synchronization methods:

- **Managed copy:** Creates an independent copy in the selected agent directory.
- **Directory symbolic link:** Connects the agent directory to the central copy. Windows may require Developer Mode or elevated permissions.

UASM will not take over a skill directory it does not manage. When a managed copy is synchronized again, UASM updates it only if the installed copy is unchanged; it keeps a recovery backup first. Local edits are preserved and block automatic updates or removal. Managed integrations can be removed from the Capability Explorer. Uninstall integrations before changing an agent's configured directory or relocating central storage. Connected agents need none of this: connecting replaces their integrations, and they follow the library when it moves.

## Command-line tool

UASM comes with `uasm-cli`, a program for coding agents and scripts. It uses the same library and settings as the app, and works while the app is open or closed. **Settings** shows where it is. **Add the skill for my agents** puts a skill named `manage-skills` in the library, which teaches connected agents to use the program instead of writing into skill folders.

- `uasm-cli list`, `show <skill>`, `search <words>`, `agents`, `presets` and `status` only read. `list --tag <tag>` shows the skills with a tag.
- `uasm-cli install <GitHub link | owner/repo@skill | folder>` inspects a skill, then installs it.
- `uasm-cli enable <skill> --for <agent>` and `disable` switch a skill for a connected agent. `preset apply <preset> --for <agent>` and `preset remove` switch a group.
- `uasm-cli updates` checks for new versions, and `update <skill>` or `update --all` installs them.
- `uasm-cli remove <skill>` removes a skill and keeps a copy in `Backups`. `uasm-cli sync` brings connected agents in step.

Every command accepts `--json`, and every command that makes a change accepts `--dry-run`. Medium risk and removal need `--yes`, high risk also needs `--accept-high-risk`, and replacing your own edits needs `--replace-edits`. The program never runs skill files and never connects or disconnects agents. `uasm-cli help` lists everything.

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

UASM is designed for local use. Skill files and application settings remain on the user's device, unless you turn on Git backup, which uploads the library to the repository you choose. No cloud account is required. Marketplace searches are sent to skills.sh, skills and updates are downloaded from GitHub, and dependency names and versions are sent to the OSV service during an inspection.

## Development

Install [Node.js](https://nodejs.org/) and [Rust](https://rustup.rs/), then run `npm install`.

- `npm run tauri dev` starts the app.
- `npm test` runs the interface tests, and `cargo test` in `src-tauri` runs the backend tests.
- `npm run tauri build` creates an installer, with `uasm-cli` next to the app. During development, build it with `cargo build --bins` in `src-tauri`.

The interface keeps its state in `src/hooks`, with one component per view and dialog in `src/components`. The backend has one module per area in `src-tauri/src`. `cargo test -- --ignored` also runs the test that needs an internet connection.

The marketplace, update, and preset features were inspired by [Skills Manager](https://github.com/xingkongliang/skills-manager) (MIT), which was also the reference for the folders of several supported agents and for project skill folders. Skill health, tags, and skill creation follow ideas from [asm](https://github.com/luongnv89/asm) (MIT); the command palette and the command-line tool follow ideas from [Skills-Manager](https://github.com/jiweiyeah/Skills-Manager) (MIT) and asm; the team list, project suggestions, and activity log follow ideas from [SkillKit](https://github.com/rohitg00/skillkit) (Apache-2.0). No code was copied.

## Windows release security

Windows release binaries must be Authenticode-signed and RFC 3161 timestamped before publication. Add a code-signing PFX as the repository secrets `WINDOWS_PFX_BASE64` and `WINDOWS_PFX_PASSWORD`; the release workflow refuses to publish an unsigned binary.

Signed releases should use the same approved certificate for every release, and the asset SHA-256 checksum should be published alongside the installer. Microsoft Defender false-positive reports can be submitted through the [Microsoft Security Intelligence portal](https://www.microsoft.com/wdsi/filesubmission).
