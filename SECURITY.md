# Security Policy

UASM handles skills from the internet, changes the folders and configuration of coding agents, and stores secrets for MCP servers. Reports of security problems are very welcome.

## Supported versions

Security fixes are made for the [latest release](https://github.com/Hacknova49/Open-Source-universal-agent-skill-manager/releases/latest) and the `main` branch. Please check that the problem still exists there. Older versions do not receive fixes.

## Reporting a vulnerability

**Do not open a public issue.** Use the [private reporting form](https://github.com/Hacknova49/Open-Source-universal-agent-skill-manager/security/advisories/new), which only the maintainer can read.

Please include:

- the UASM version (`uasm-cli --version`) and your Windows version;
- the steps to reproduce the problem, with a minimal, harmless skill, archive or configuration if one is needed;
- what an attacker could do with it, and what they need first.

Remove real tokens, passwords and personal paths from logs and files before you send them.

UASM is maintained by a small project, so there is no guaranteed response time. Please keep the problem private until a fix is released or a disclosure date has been agreed. You will be credited in the advisory if you wish. There is no bug bounty.

## In scope

- Running code from a skill, archive or repository during import, preview, inspection or update.
- Writing or deleting files outside the intended folders, for example through crafted archive paths or links.
- Getting past the limits on archives or the checks that block private and local network addresses.
- Secrets from the credential store ending up in settings, configuration files, logs or Git backups.
- Installing or updating a skill without the review or confirmation that UASM promises, in the app or in `uasm-cli`.
- Script injection or misuse of backend commands in the app's window.
- Problems in the release workflow or the published installers.

## Usually not in scope

- **A harmful skill that the inspection does not flag, or a false positive.** The checks are static and cannot prove that a skill is safe. Report these as an ordinary bug, without publishing working malicious code. A way to hide a file or its contents from the inspection altogether is in scope.
- **What an agent does with a skill** after you install it, or a vulnerability in an agent, MCP server or skill made by someone else. Report it to its maintainers.
- **Attacks that need an account or computer that is already compromised.**
- **Windows SmartScreen warnings** for installers that are not code-signed.

## Checking a download

Download installers only from this repository's [Releases page](https://github.com/Hacknova49/Open-Source-universal-agent-skill-manager/releases). GitHub shows a SHA-256 digest beside each file there. Compare it with:

```powershell
Get-FileHash .\<installer>.exe -Algorithm SHA256
```
