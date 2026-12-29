import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { confirm } from "@tauri-apps/plugin-dialog";
import type { GitBackupEntry, GitBackupItem, GitBackupResult, GitBackupStatus, GitBackupVersionSkill, GitRestoreResult } from "../types/gitBackup";
import type { PartOptions } from "./partOptions";

const skills = (count: number) => `${count} ${count === 1 ? "skill" : "skills"}`;

function describe(result: GitBackupResult) {
  const parts: string[] = [];
  if (result.uploaded.length > 0) parts.push(`uploaded ${skills(result.uploaded.length)}`);
  if (result.received.length > 0) parts.push(`received ${skills(result.received.length)}`);
  if (parts.length === 0 && (result.detailsUploaded || result.detailsReceived)) parts.push("updated categories, tags, presets and groups");
  const done = parts.length > 0 ? `Synchronized: ${parts.join(", ")}.` : "Everything is up to date.";
  const risky = result.received.filter((change) => change.riskLevel === "high").map((change) => change.skill);
  return [
    done,
    risky.length > 0 && `Rated high risk: ${risky.join(", ")}.`,
    result.backupPath && `Replaced versions are in ${result.backupPath}.`,
    result.status.items.length > 0 && `${skills(result.status.items.length)} left out; see below.`,
  ].filter(Boolean).join(" ");
}

/** Backing up the library to the user's Git repository, and keeping computers in step. */
export function useGitBackup({ state, view, setBusy, setError, setStatusMessage, refresh }: PartOptions) {
  const [status, setStatus] = useState<GitBackupStatus | null>(null);
  const [history, setHistory] = useState<GitBackupEntry[]>([]);
  const [url, setUrl] = useState("");
  /** The history entry that is open, with its skills. */
  const [version, setVersion] = useState<{ entry: GitBackupEntry; skills: GitBackupVersionSkill[] } | null>(null);
  /** Shown inside the open dialog, which covers the window's own messages. */
  const [dialogError, setDialogError] = useState("");
  const initialized = Boolean(state?.initialized);

  // `refresh` loads a new state, also after a synchronization in the background. That loads
  // the status and the history again.
  useEffect(() => {
    if (view !== "backup" || !initialized) return;
    let current = true;
    const failed = (reason: unknown) => { if (current) setError(String(reason)); };
    invoke<GitBackupStatus>("get_git_backup_status")
      .then((loaded) => { if (current) setStatus(loaded); })
      .catch(failed);
    invoke<GitBackupEntry[]>("get_git_backup_history")
      .then((loaded) => { if (current) setHistory(loaded); })
      .catch(failed);
    return () => { current = false; };
  }, [view, initialized, state]);

  /** Runs one task with its progress text; returns whether it succeeded. */
  async function run(message: string, task: () => Promise<void>, showError = setError) {
    setBusy(message);
    showError("");
    try {
      await task();
      return true;
    } catch (reason) {
      showError(String(reason));
      return false;
    } finally {
      setBusy("");
    }
  }

  /** Runs a command that synchronizes. It can change the library even if it fails later. */
  async function synchronize(message: string, command: string, args?: Record<string, unknown>) {
    const done = await run(message, async () => {
      const result = await invoke<GitBackupResult>(command, args);
      setStatus(result.status);
      setStatusMessage(describe(result));
    });
    try {
      await refresh();
    } catch (reason) {
      setError(String(reason));
    }
    return done;
  }

  async function connect() {
    if (await synchronize("Connecting and synchronizing. Git may ask you to sign in...", "connect_git_backup", { url: url.trim() })) setUrl("");
  }

  async function disconnect() {
    if (!await confirm("Stop using this repository? Your library and the repository stay as they are.")) return;
    await run("Disconnecting...", async () => {
      setStatus(await invoke<GitBackupStatus>("disconnect_git_backup"));
      setHistory([]);
    });
  }

  const syncNow = () => synchronize("Synchronizing with the repository...", "sync_git_backup");

  const setAutomatic = (enabled: boolean) => run("Saving...", async () => {
    setStatus(await invoke<GitBackupStatus>("set_git_backup_automatic", { enabled }));
  });

  async function resolveConflict(item: GitBackupItem, choice: "mine" | "other" | "both") {
    const question = item.missingThere
      ? `Delete "${item.skill}" from this library, as on the other computer? Your version is kept in Backups.`
      : `Use the other version of "${item.skill}"${item.securityReport?.riskLevel === "high" ? ", which is rated high risk" : ""}? Your version is kept in Backups.`;
    if (choice === "other" && !await confirm(question)) return;
    await synchronize(`Synchronizing ${item.skill}...`, "resolve_git_backup_conflict", { skill: item.skill, choice });
  }

  async function approve(item: GitBackupItem) {
    const question = item.kind === "risk"
      ? `Bring in "${item.skill}" although it is rated high risk? Your agents can then use it.`
      : `Upload "${item.skill}" with everything in it? ${item.detail} It then stays in the repository's history, even if you delete it later.`;
    if (!await confirm(question)) return;
    await synchronize(`Synchronizing ${item.skill}...`, "approve_git_backup_skill", { skill: item.skill, kind: item.kind });
  }

  async function openVersion(entry: GitBackupEntry) {
    setDialogError("");
    await run("Opening this version...", async () => {
      setVersion({ entry, skills: await invoke<GitBackupVersionSkill[]>("get_git_backup_version", { commit: entry.commit }) });
    });
  }

  function closeVersion() {
    setVersion(null);
    setDialogError("");
  }

  /** Reports a restore, and compares the open version with the library again. */
  async function finishRestore(commit: string, result: GitRestoreResult) {
    if (result.restored.length > 0) {
      setStatusMessage(`Restored ${result.restored.join(", ")}.${result.backupPath ? ` The versions from before are in ${result.backupPath}.` : ""} The next synchronization uploads this.`);
    }
    const problems = [
      ...result.skipped,
      ...result.highRisk.map((skill) => `${skill}: This version is rated high risk. Restore it by itself if you trust it.`),
    ];
    if (problems.length > 0) setDialogError(`Not restored:\n${problems.join("\n")}`);
    const compared = await invoke<GitBackupVersionSkill[]>("get_git_backup_version", { commit });
    setVersion((open) => open && open.entry.commit === commit ? { ...open, skills: compared } : open);
    await refresh();
  }

  async function restoreSkill(skill: string) {
    if (!version) return;
    const { commit } = version.entry;
    if (!await confirm(`Restore this version of "${skill}"? The version in your library is kept in Backups.`)) return;
    await run(`Restoring ${skill}...`, async () => {
      const restore = (acceptHighRisk: boolean) => invoke<GitRestoreResult>("restore_git_backup_skill", { commit, skill, acceptHighRisk });
      let result = await restore(false);
      if (result.highRisk.length > 0) {
        if (!await confirm(`This version of "${skill}" is rated high risk. Restore it anyway?`)) return;
        result = await restore(true);
      }
      await finishRestore(commit, result);
    }, setDialogError);
  }

  async function restoreLibrary() {
    if (!version) return;
    const { commit } = version.entry;
    const changed = version.skills.filter((item) => item.status !== "same").length;
    if (!await confirm(`Restore ${skills(changed)} from this version? UASM first copies your whole library to Backups. Skills that this version does not have stay in the library.`)) return;
    await run("Restoring the library...", async () => {
      await finishRestore(commit, await invoke<GitRestoreResult>("restore_git_backup_library", { commit }));
    }, setDialogError);
  }

  return {
    status,
    history,
    url,
    setUrl,
    version,
    dialogError,
    connect,
    disconnect,
    syncNow,
    setAutomatic,
    resolveConflict,
    approve,
    openVersion,
    closeVersion,
    restoreSkill,
    restoreLibrary,
  };
}
