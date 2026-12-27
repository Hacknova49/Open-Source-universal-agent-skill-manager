// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { BackupView } from "./components/views/BackupView";
import { useGitBackup } from "./hooks/useGitBackup";
import type { Uasm } from "./hooks/useUasm";
import type { AppState } from "./types";
import type { GitBackupItem, GitBackupResult, GitBackupStatus, GitRestoreResult } from "./types/gitBackup";

const { invoke, confirm } = vi.hoisted(() => ({ invoke: vi.fn(), confirm: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ confirm, open: vi.fn() }));

const state: AppState = {
  initialized: true, storagePath: "C:\\library", skillsPath: "C:\\library\\Skills", downloadsPath: "C:\\data\\source-staging", missingStoragePath: null, storageSizeBytes: 0, autoConnect: false,
  agents: [], skills: [],
};
const url = "https://github.com/me/library.git";
const disconnected: GitBackupStatus = {
  gitAvailable: true, url: null, automatic: false, lastSync: null, lastError: null, pendingChanges: 0, items: [],
};
const connected: GitBackupStatus = { ...disconnected, url, lastSync: 1_700_000_000 };
const item = (skill: string, kind: GitBackupItem["kind"]): GitBackupItem => ({
  skill, kind, detail: `About ${skill}.`, missingHere: false, missingThere: false, securityReport: null,
});
const result = (status: GitBackupStatus): GitBackupResult => ({
  uploaded: [{ skill: "a", change: "added", riskLevel: null }], received: [], detailsUploaded: false, detailsReceived: false,
  backupPath: null, status,
});

type Arguments = Record<string, unknown>;
let answers: Record<string, unknown>;
const refresh = vi.fn(async () => {});
const setStatusMessage = vi.fn();
const calls = (command: string) => invoke.mock.calls.filter(([name]) => name === command).map(([, args]) => args);

function Wrapper() {
  const part = useGitBackup({ state, view: "backup", setBusy: () => {}, setError: () => {}, setStatusMessage, refresh });
  return <BackupView part={part} app={{ busy: "" } as unknown as Uasm} state={state} />;
}

beforeEach(() => {
  answers = { get_git_backup_status: disconnected, get_git_backup_history: [] };
  vi.clearAllMocks();
  confirm.mockResolvedValue(true);
  invoke.mockImplementation(async (command: string, args?: Arguments) => {
    if (!(command in answers)) throw new Error(`Unexpected command: ${command}`);
    const answer = answers[command];
    return typeof answer === "function" ? answer(args) : answer;
  });
});
afterEach(cleanup);

it("connects only after the user confirms that the repository is private", async () => {
  answers.connect_git_backup = result(connected);
  render(<Wrapper />);
  fireEvent.change(await screen.findByLabelText("Repository address"), { target: { value: ` ${url} ` } });
  const button = screen.getByText<HTMLButtonElement>("Connect and synchronize");
  expect(button.disabled).toBe(true);
  fireEvent.click(screen.getByLabelText(/The repository is private/));
  fireEvent.click(button);
  expect(await screen.findByText("Synchronize now")).toBeTruthy();
  expect(calls("connect_git_backup")).toEqual([{ url }]);
  expect(setStatusMessage).toHaveBeenCalledWith("Synchronized: uploaded 1 skill.");
});

it("lets the user solve conflicts and approve held skills", async () => {
  answers.get_git_backup_status = { ...connected, items: [item("a", "conflict"), item("b", "secret"), item("c", "skipped")] };
  answers.resolve_git_backup_conflict = result({ ...connected, items: [item("b", "secret")] });
  answers.approve_git_backup_skill = result(connected);
  render(<Wrapper />);
  fireEvent.click(await screen.findByLabelText("Keep both versions of a"));
  await waitFor(() => expect(calls("resolve_git_backup_conflict")).toEqual([{ skill: "a", choice: "both" }]));
  expect(confirm).not.toHaveBeenCalled();
  await waitFor(() => expect(refresh).toHaveBeenCalledOnce());

  confirm.mockResolvedValueOnce(false);
  fireEvent.click(await screen.findByLabelText("Upload b"));
  await waitFor(() => expect(confirm).toHaveBeenCalledOnce());
  expect(calls("approve_git_backup_skill")).toEqual([]);
  fireEvent.click(screen.getByLabelText("Upload b"));
  await waitFor(() => expect(calls("approve_git_backup_skill")).toEqual([{ skill: "b", kind: "secret" }]));
});

it("asks again before it restores a high-risk version", async () => {
  const restored = (more: Partial<GitRestoreResult>): GitRestoreResult => ({ restored: [], highRisk: [], skipped: [], backupPath: null, ...more });
  answers.get_git_backup_status = connected;
  answers.get_git_backup_history = [{ commit: "c1", date: 1_700_000_000, message: "Backup from desk", changes: [{ skill: "a", change: "added", riskLevel: null }] }];
  answers.get_git_backup_version = [{ skill: "a", status: "different" }, { skill: "b", status: "same" }];
  answers.restore_git_backup_skill = (args: Arguments) => args.acceptHighRisk ? restored({ restored: ["a"] }) : restored({ highRisk: ["a"] });
  render(<Wrapper />);
  expect(await screen.findByText("Added a")).toBeTruthy();
  fireEvent.click(screen.getByText("Restore..."));
  const dialog = within(await screen.findByRole("dialog"));
  expect(dialog.queryByText("b")).toBeNull();
  answers.get_git_backup_version = [{ skill: "a", status: "same" }, { skill: "b", status: "same" }];
  fireEvent.click(dialog.getByLabelText("Restore a"));
  expect(await screen.findByText(/already has every skill/)).toBeTruthy();
  expect(confirm).toHaveBeenCalledTimes(2);
  expect(calls("restore_git_backup_skill")).toEqual([
    { commit: "c1", skill: "a", acceptHighRisk: false }, { commit: "c1", skill: "a", acceptHighRisk: true },
  ]);
});
