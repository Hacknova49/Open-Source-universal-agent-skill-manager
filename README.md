<h1 align="center">
  <img src="docs/images/logo.png" alt="UASM: Universal Agent Skill Manager" width="400">
</h1>

<p align="center">
  <strong>One skill library for all your AI coding agents.</strong><br>
  A local-first Windows app to find, check, organize and share skills across agents, without copying files by hand.
</p>

<p align="center">
  <a href="https://github.com/Hacknova49/Open-Source-universal-agent-skill-manager/actions/workflows/ci.yml"><img alt="CI status" src="https://github.com/Hacknova49/Open-Source-universal-agent-skill-manager/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <!-- <a href="https://github.com/Hacknova49/Open-Source-universal-agent-skill-manager/stargazers"><img alt="GitHub stars" src="https://img.shields.io/github/stars/Hacknova49/Open-Source-universal-agent-skill-manager?style=flat&logo=github&color=0071e3"></a> -->
  <img alt="Platform: Windows" src="https://img.shields.io/badge/platform-Windows-0071e3">
  <a href="#supported-agents"><img alt="Agents: 24" src="https://img.shields.io/badge/agents-24-0071e3"></a>
  <a href="https://tauri.app"><img alt="Built with Tauri 2" src="https://img.shields.io/badge/Tauri-2-24c8db?logo=tauri&logoColor=white"></a>
  <a href="https://www.rust-lang.org"><img alt="Backend: Rust" src="https://img.shields.io/badge/Rust-backend-b7410e?logo=rust&logoColor=white"></a>
</p>

<p align="center">
  <a href="#what-it-does">What it does</a> ·
  <a href="#shortcuts-in-any-chat">Shortcuts</a> ·
  <a href="#supported-agents">Supported agents</a> ·
  <a href="#install">Install</a> ·
  <a href="#first-steps">First steps</a> ·
  <a href="#command-line-tool">Command line</a> ·
  <a href="#privacy-and-storage">Privacy</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/dashboard-dark.png">
    <img src="docs/images/dashboard-light.png" alt="The UASM dashboard with the number of skills, the connected agents and recent skills">
  </picture>
</p>

## What it does

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/skills.png" alt="The Skill Explorer with skills as cards, each with a status dot, coloured tags and the logos of its agents">
      <h3><a href="#importing-skills">One library</a></h3>
      <p>Search, edit and export every skill in one place. Tags are added for you, and a green dot shows which skills are active.</p>
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/capabilities.png" alt="A table of skills and agents with a switch in each cell">
      <h3><a href="#the-global-directory">A switch for every agent</a></h3>
      <p>Turn each skill on or off per agent. The files are stored only once.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/groups.png" alt="Three skill groups with a status dot and a switch for each agent">
      <h3><a href="#skill-groups">Skill groups</a></h3>
      <p>Keep skills that belong together in a group, while you install them or by tag, turn them all on or off at once, and share them with a friend.</p>
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/shortcuts.png" alt="The Shortcuts page with a group and two skills that have their own keys">
      <h3><a href="#shortcuts-in-any-chat">Shortcuts in any chat</a></h3>
      <p>Press a key in your agent's chat, or search for a skill right there, and UASM types <code>/skill-name</code> for you.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/marketplace.png" alt="Search results from the marketplace and the list of sources">
      <h3><a href="#marketplace">Marketplace and GitHub</a></h3>
      <p>Find skills on skills.sh or preview any GitHub repository, then keep them up to date.</p>
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/security.png" alt="The Security Center with four counts and three skills that need attention">
      <h3><a href="#skill-sources-and-security-inspection">Inspected before you install</a></h3>
      <p>Static checks flag risky commands, hidden code and known vulnerabilities, and the Security Center shows what needs you first. Skill files are never run.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/health.png" alt="Estimated tokens per message for each agent and the heaviest skills">
      <h3><a href="#skill-health-and-editing">Skill health</a></h3>
      <p>See what your skills cost in tokens per message, which ones overlap, and what to improve.</p>
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/presets.png" alt="Two presets with a switch for each agent">
      <h3><a href="#presets">Presets</a></h3>
      <p>Save the set of skills for a kind of work, and let an agent use only that set with one click.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/projects.png" alt="A project with its skills, team list and suggestions">
      <h3><a href="#project-skills">Project skills</a></h3>
      <p>Compare the skills in a repository with your library and share a skill list with your team.</p>
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/backup.png" alt="A connected backup repository and two skills that need a decision">
      <h3><a href="#git-backup-and-several-computers">Git backup</a></h3>
      <p>Back up to your own private repository and keep several computers in step.</p>
    </td>
  </tr>
</table>

It also manages [MCP servers and their secrets](#mcp-configuration-and-capabilities) and has a [command-line tool](#command-line-tool) that agents can use themselves. The screenshots show sample data.

## Shortcuts in any chat

Call a skill without leaving the chat or remembering its name. Press a shortcut while you write to your agent, and UASM types the command for you.

### 1. Choose the keys

Open **More > Shortcuts**, find a skill or a group, press the keys you want, and choose **Assign**.

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/shortcut-skill.png" alt="The skill api-design with Ctrl+Alt+A entered and the Assign button">
      <p><strong>For a skill:</strong> <code>Ctrl+Alt+A</code> will type <code>/api-design</code>.</p>
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/shortcut-group.png" alt="The group Web with the shortcut Ctrl+Alt+W and the buttons Update and Remove">
      <p><strong>For a group:</strong> <code>Ctrl+Alt+W</code> types the commands of every active skill in Web.</p>
    </td>
  </tr>
</table>

### 2. Press them in your agent's chat

Click into the chat, press the shortcut, add your request and send it. UASM never presses Enter for you.

<p align="center">
  <img src="docs/images/shortcut-typing.svg" alt="Illustration: Ctrl+Alt+R types /security-review into a chat, and Ctrl+Alt+W types /frontend-design /webapp-testing, the commands of a group">
</p>

### Or search without leaving the chat

You do not need a shortcut for every skill. Press `Ctrl+Shift+Space` in the chat, type part of a name, and press Enter. The command is typed where you were writing.

<p align="center">
  <img src="docs/images/skill-picker.png" alt="The skill picker with the search word web: the group Web and the skill webapp-testing, with Claude Code as the agent" width="560">
</p>

### Good to know

- **One shortcut for a whole group:** the shortcut of a group types the commands of all its active skills.
- **Fits the agent:** Codex gets `$skill-name`, other agents get `/skill-name`, and only skills that are active in that agent are typed.
- **Runs in the background:** close the window and UASM stays in the tray, ready for the next shortcut.

Typing into a chat works on Windows. See [Invocation and shortcuts](#invocation-and-shortcuts) for the details and limits.

## Supported agents

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/agents-dark.png">
    <img src="docs/images/agents-light.png" alt="The 24 supported coding agents, listed below">
  </picture>
</p>

<details>
<summary>The list as text</summary>

OpenAI Codex, Claude Code, Cursor, Windsurf, Gemini CLI, GitHub Copilot, Cline, Continue, Goose, OpenCode, Antigravity, Qwen Code, Kiro, TRAE, Roo Code, Kilo Code, Factory Droid, OpenClaw, Augment, Junie, CodeBuddy, iFlow CLI, Grok Build CLI, Amp.

</details>

An agent counts as installed when UASM finds its command, application, or editor extension. GitHub Copilot is built into VS Code, so it counts when VS Code is installed and `~/.copilot` exists. Settings folders left behind by an uninstalled agent are ignored. If the result is wrong, use **Mark as installed** or **Not installed? Hide** in **Coding Agents**.

You can also register another coding agent by selecting its skill directory. UASM can manage integrations in that directory, but custom agents do not have a verified native invocation adapter; the launcher uses the same review-and-paste prompt flow. Remove a registered agent from its card in **Coding Agents**; its files are left unchanged.

## Install

Download the `-setup.exe` file from the [latest release](https://github.com/Hacknova49/Open-Source-universal-agent-skill-manager/releases/latest) and run it on 64-bit Windows.

The installer is not code-signed, so Windows SmartScreen may show a warning. Before you run it, compare its SHA-256 checksum with the `.sha256` file of the release:

```powershell
Get-FileHash .\*-setup.exe -Algorithm SHA256
```

### Build from source

A release can be older than this page; build UASM yourself to get the newest features. Install [Node.js](https://nodejs.org/) and [Rust](https://rustup.rs/), then run:

```powershell
git clone https://github.com/Hacknova49/Open-Source-universal-agent-skill-manager.git
cd Open-Source-universal-agent-skill-manager
npm install
npm run tauri build
```

The installer is written to `src-tauri/target/release/bundle/nsis`. To only try the app, run `npm run tauri dev` instead of the last command.

## First steps

1. Open Universal Agent Skill Manager.
2. Choose a folder for your skill library, the global directory. UASM finds the installed agents, moves their skills there, and connects them. Nothing else is needed.
3. Optionally, disconnect individual agents or give them a different directory from **Coding Agents**.
4. Import a skill folder or ZIP file, preview a GitHub repository, or provide a ZIP archive URL.
5. Review the static inspection findings before installing a staged skill, then choose the agents that should receive it.
6. Search, organize, synchronize, export, and invoke skills from the Skill Explorer.

## Importing skills

A skill folder must contain a `SKILL.md` file. UASM reads its supported metadata and inspects the skill locally before installation.

The Skill Explorer supports search across names, descriptions, authors, declared compatibility, and dependencies; category and name/tag/version sorting; sections by tag or by skill group; and grid or list layouts. The dot in front of a skill is green when at least one agent has it, and gray when none does. Choose **View details** in the menu (•••) of a skill to review the skill's author, version, category, source, declared compatibility, dependencies, inspection status, and central path. Metadata not declared by a skill is shown as unspecified.

GitHub repository and ZIP imports are staged for review before installation. A GitHub link to a branch or folder (`/tree/branch/folder`) previews only that part of the repository. When a preview has several skills, install them one by one, all at once, or all except those with high-risk findings. ZIP archives can be selected locally or downloaded from HTTPS URLs and are subject to compressed-size, extracted-size, per-file, and file-count limits. Remote hosts and redirect destinations are checked against private and local network addresses.

Private GitHub repositories can be previewed by saving a personal access token with read-only repository contents access in the operating system credential store from the **Your sources** panel. UASM does not write the token to its settings or MCP configuration files; remove it from the same panel when it is no longer needed.

When central skill storage is configured, UASM watches it for external file changes and refreshes the displayed library automatically.

The same menu has **Edit category** to assign a custom category without changing the skill files. UASM tags every skill once by itself, from the tags its author declared and from words in its name and description; this happens on your computer, also for skills that were already in the library, and tags you remove do not come back. Select **+** next to the tags on a skill's card to add or remove your own tags. Select a tag, or search for `#tag`, to list the skills that have it. The bottom of the card shows where the skill came from, its category, and the logos of the agents that have it; the **+** there gives it to another agent. Select **Export ZIP** to export one skill, or select multiple skills in the Skill Explorer and export them together. Collection archives include a metadata manifest.

Press `Ctrl+K` anywhere in the window to jump to a page, a skill, or an action by typing part of its name. The dashboard lists the most recent changes UASM made; this log stays on your computer.

## Marketplace

**Sources** searches the public [skills.sh](https://skills.sh) directory. Choosing a result downloads its GitHub repository, inspects only that skill, and shows the findings before you install it. Read its `SKILL.md` first with **Read SKILL.md**; it is shown as plain text. Results that are not in a GitHub repository are left out.

## Updating skills

UASM remembers the repository, branch, and folder of every skill installed from GitHub or the marketplace. **Check for updates** in the Skill Explorer downloads each repository once and shows, for each skill that changed, which files differ and what the inspection finds in the new version. Nothing is replaced until you choose **Update**. The replaced version is kept in `Backups`, and connected agents get the new one at once.

If you edited a skill, UASM says so and asks before replacing your edits. Edited and high-risk skills are not part of the combined update. Skills that were already in the library have no known source; install the same skill again from GitHub, and if it is identical, UASM only records where it came from.

## Skill groups

A group holds skills that belong together, such as everything for Blender. Type a name under **Skill group** while you review skills to install: the installed skills are put into that group, which is created if it is new. You can also select skills in the Skill Explorer and choose **Add to group**, or group the Skill Explorer by tag and save a tag's skills as a group. When you create or edit a group, **Add all skills with a tag** chooses every skill that has it.

In **Groups**, turn all skills of a group on or off for one connected agent, or for all of them. The dot of a group is green when all of its skills are active, half green when only some are, and gray when none is. **Set shortcut** in its menu (•••) gives the group a [keyboard shortcut](#invocation-and-shortcuts). When you edit a preset or add skills to a project, select a group to choose all of its skills at once. The preset or project gets the skills the group has at that moment; later changes to the group do not change it.

### Sharing a group

The menu (•••) of a group has two ways to share it:

- **Copy share code** copies a short text that lists where the skills are on GitHub. It works for skills that were installed from GitHub or the marketplace. UASM tells you which skills it left out, and which ones you edited: the code leads to the version on GitHub, without your edits. The code contains the names of the group, the repositories and the folders, and nothing else.
- **Share as ZIP file** puts the skills themselves into a file, also those you wrote or edited.

To add a group someone sent you, open **Groups** and choose **Add shared**. UASM downloads or unpacks the skills, inspects each one, and shows the findings. Nothing is installed until you choose it, and the installed skills are put into a group with the shared name. Skills in a private repository need a [GitHub token](#importing-skills) with access to it.

## Presets

A preset is a named group of skills. Select skills in the Skill Explorer and use **Save as preset**, or create one in **Presets**. For each connected agent you can turn a preset on, turn it off, or use only that preset, which turns every other skill off for the agent. A preset copies nothing: it changes which library skills the agent's folder shows.

## Skill health and editing

**Health** checks your library on this computer; the report sends nothing anywhere.

- **Context cost:** an agent reads the name and description of every skill that is turned on with each message. Health estimates this cost for each connected agent, ranks the heaviest skills, and lets you turn a skill off for that agent. Token counts are estimates and are marked with "~".
- **Duplicates and overlap:** it finds skills with the same files, skills with the same name, and skills that seem to do the same job, with the words they share. This is only advice; nothing is removed until you choose **Remove**.
- **Quality:** each skill gets a score from 0 to 100 and a list of what to improve, such as a missing description, very long instructions, or links to files that do not exist. The score checks how `SKILL.md` is written. It does not prove that the skill works.

**New skill** creates a skill from a short form and opens it for editing. **Edit** changes a skill's `SKILL.md` in the app. Each save keeps the old version in `Backups`, inspects the skill again, and gives the new version to connected agents. If another program changed the file after you opened it, UASM does not overwrite it. Files over 1 MB must be edited in another program.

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
- **What is uploaded:** everything inside your skills, plus categories, tags, presets, groups and update sources. Skills that seem to contain keys or passwords wait for your approval. This check cannot find every secret.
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

Give a skill or a skill group a keyboard shortcut in **Shortcuts**, then use it while you write to an agent: click into the chat, press the shortcut, and UASM types the command of the skill, such as `/code-review`. The shortcut of a group types the commands of all its skills, `/skill-one /skill-two`. This works on Windows, in any app with a text field, while UASM runs; closing the window keeps it in the tray, and it can start there when you sign in.

- **Only active skills are typed.** UASM recognizes the apps of several agents, and agents that a terminal names in its title. For any other window, such as a browser or a terminal without a telling title, it uses the agent chosen for the skill, or the default agent. If the skill is not active in that agent, UASM opens and says so.
- **Nothing is sent.** Enter is never pressed, so you can add your request first.
- **The command fits the agent.** Codex mentions skills as `$name`; every other agent gets `/folder-name`. Not every agent has such a command for each skill, and some only accept a command at the start of the message. Claude Code runs up to six in one message.
- Shortcuts are one key with Ctrl, Alt, or the Windows key, or a function key. Sequences such as `Ctrl+C, C` are not possible, and keys that every app needs, such as `Ctrl+C`, are refused.
- Windows does not let UASM type into a program that runs as administrator.

The **skill picker** has its own shortcut (default: `Ctrl+Shift+Space`; change it in **Shortcuts**). It opens over the app you are in and lists your skills and groups, those that are active in this agent first. Enter types the command of the selected one, and Escape closes the picker. It follows the same rules as the shortcuts above.

In UASM itself, when typing is switched off, and on other systems, the same shortcut opens the launcher instead. The launcher prepares a prompt that references the skill's instructions and copies it to the clipboard, for you to paste. When typing is off, the shortcut of a single skill opens it too. UASM never claims that an agent has loaded a skill.

## Skill sources and security inspection

UASM includes a small catalog of public skill directories and supports custom sources. Static inspection flags selected patterns related to prompt injection, credentials, shell commands, destructive or hidden code, network access, scripts, and programs. A skill that contains scripts is never reported as low risk, and neither is one whose dependencies could not be checked. When dependencies are found in npm, Python requirements, or Rust manifests, in the skill folder or any of its subfolders, UASM queries the public OSV vulnerability service. Network or version metadata limitations are reported honestly. Findings can include false positives; a clean report is not a guarantee of safety. UASM does not execute skill files.

The **Security Center** sorts the library by what needs you. **Need attention** lists skills with high risk, skills that were never scanned, and skills whose files may have changed since their scan, with those that an agent can use first. Each finding names its file and, where possible, its line. From there you can scan one skill or all of them, turn a skill off for every connected agent, open its folder, or mark it as reviewed. A review only holds for the files you reviewed: when they change, the skill comes back.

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


## Licence

Released under the [MIT License](LICENSE). Agent names and logos belong to their owners.
