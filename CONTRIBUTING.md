# Contributing to UASM

Thank you for helping. Bug reports, fixes, documentation and support for more coding agents are all welcome. By taking part you agree to follow the [Code of Conduct](CODE_OF_CONDUCT.md).

## Before you start

- **Bugs and ideas:** search the [existing issues](https://github.com/Hacknova49/Open-Source-universal-agent-skill-manager/issues) first, then open one with the matching form.
- **Security problems:** do not open an issue. Follow the [security policy](SECURITY.md).
- **Larger changes:** open an issue before you write the code, so that we can agree on the approach. Small fixes can go straight to a pull request.

## Set up

UASM is a Windows app. You need Windows, [Node.js](https://nodejs.org/) 24 (the version CI uses), the stable [Rust](https://rustup.rs/) toolchain, and the other [Tauri prerequisites for Windows](https://tauri.app/start/prerequisites/#windows).

Fork the repository, clone your fork, and in its folder run:

```powershell
npm install
npm run tauri dev
```

**Take care with your own skills.** The development app uses the same settings and agent folders as an installed UASM. Connecting an agent moves its skills into the library, so back up your skill folders first, or test with a spare Windows account.

## Where things are

| Path | Contents |
| --- | --- |
| `src/components` | One component per view and dialog |
| `src/hooks` | The interface's state |
| `src/types`, `src/types.ts` | Types shared with the backend |
| `src/styles` | Styles; colours and sizes are in `tokens.css` |
| `src-tauri/src` | The backend, with one module per area |
| `src-tauri/src/cli.rs` | The command-line tool, `uasm-cli` |
| `src-tauri/resources/manage-skills` | The skill that teaches agents to use `uasm-cli` |

## Check your change

These are the checks that CI runs. From the project folder:

```powershell
npm test
npm run build
```

Then in `src-tauri`, after `npm run build` has created the `dist` folder that Tauri needs:

```powershell
cargo fmt --check
cargo test --locked
```

`cargo test -- --ignored` also runs the test that needs an internet connection.

Add or update tests when behaviour changes. Interface tests are the `*.test.tsx` files in `src`; backend tests are in `src-tauri/src/tests.rs` and `src-tauri/src/tests`.

## Principles to keep

- **Never run skill files.** Skills are untrusted input: read and inspect them only.
- **Never lose a user's work.** Keep a backup before replacing or removing files, do not overwrite local edits without asking, and leave folders alone that UASM does not manage.
- **Keep secrets out of files and logs.** They belong in the operating system's credential store.
- **Stay local first.** If a change sends anything new over the network, say so in the pull request and in the README's privacy section.
- **Be honest in the interface.** Do not claim that a skill is safe or that an agent has loaded it when UASM cannot know that.

## Adding a coding agent

1. Add its definition in `src-tauri/src/agents.rs`: its skill folder, and the command, application or editor extension that proves it is installed. A settings folder alone is not proof.
2. Optionally add a logo, following [the notes on agent logos](src/assets/agents/README.md).
3. Update the agent list and count in the README.
4. In the pull request, link to the agent's documentation for its skill folder, and say whether you tested with the agent installed.

## Pull requests

- Create a branch from `main` and keep each pull request to one subject.
- Write a short commit message that says what changed.
- Fill in the pull request template, and add screenshots in light and dark mode for visible changes.
- Update the README when the way something works for users changes.
- Do not commit build output or installers.

Contributions are released under the project's [MIT License](LICENSE).
