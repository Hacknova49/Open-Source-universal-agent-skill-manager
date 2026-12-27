// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { HealthView } from "./components/views/HealthView";
import { useHealth } from "./hooks/useHealth";
import type { Uasm } from "./hooks/useUasm";
import type { Agent, AppState, Skill } from "./types";
import type { HealthReport, SkillDocument } from "./types/health";

const { invoke, confirm } = vi.hoisted(() => ({ invoke: vi.fn(), confirm: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ confirm, open: vi.fn() }));

const claude: Agent = {
  id: "claude", name: "Claude Code", custom: false, detected: true, detectedBy: "claude.exe",
  leftoverConfig: false, presence: null, configPath: null, skillPath: "C:\\home\\.claude\\skills",
  manualPath: null, nativePath: "C:\\home\\.claude\\skills", usesGlobalDirectory: false, skillCount: 0,
  supportsNativeSkills: true, connected: true, connectionProblem: null, linkStyle: "mirror", copiedSkills: 0,
};
const skill = (id: string): Skill => ({
  id, name: `skill-${id}`, description: "", category: "Design", path: `C:\\library\\${id}`, source: "Local",
  version: null, author: null, compatibility: [], dependencies: [], tags: [],
});
const state: AppState = {
  initialized: true, storagePath: "C:\\library", skillsPath: "C:\\library\\Skills", downloadsPath: "C:\\data\\source-staging", missingStoragePath: null, storageSizeBytes: 0, autoConnect: false,
  agents: [claude], skills: [skill("a"), skill("b")],
};
const report: HealthReport = {
  agents: [{ agentId: "claude", agentName: "Claude Code", skills: 2, residentTokens: 1300, bodyTokens: 5000 }],
  overlaps: [{ kind: "similar", skillIds: ["a", "b"], sharedWords: ["changelog", "release"] }],
  skills: [
    { skillId: "a", skillName: "skill-a", residentTokens: 300, bodyTokens: 2000, score: 95, grade: "A", advice: [], agentIds: ["claude"] },
    { skillId: "b", skillName: "skill-b", residentTokens: 1000, bodyTokens: 3000, score: 55, grade: "F", advice: [{ text: "Add a description.", points: 40 }], agentIds: ["claude"] },
  ],
};
const opened: SkillDocument = {
  skillId: "a", skillName: "skill-a", path: "C:\\library\\a", text: "old", hash: "1",
  files: [{ name: "scripts/run.py", bytes: 2048 }], backupPath: null, securityReport: null, warnings: [],
};

let answers: Record<string, unknown>;
const app = { busy: "", connectedAgents: [claude], removeSkill: vi.fn(), setGlobalSkill: vi.fn(), setView: vi.fn() };
const refresh = vi.fn(async () => {});
const calls = (command: string) => invoke.mock.calls.filter(([name]) => name === command).map(([, args]) => args);

function Wrapper() {
  const part = useHealth({ state, view: "health", setBusy: () => {}, setError: () => {}, setStatusMessage: () => {}, refresh });
  return <HealthView part={part} app={app as unknown as Uasm} state={state} />;
}

beforeEach(() => {
  answers = { get_skill_health: report, open_skill_document: opened };
  vi.clearAllMocks();
  confirm.mockResolvedValue(false);
  invoke.mockImplementation(async (command: string) => {
    if (!(command in answers)) throw new Error(`Unexpected command: ${command}`);
    const answer = answers[command];
    if (answer instanceof Error) throw answer;
    return answer;
  });
});
afterEach(cleanup);

it("ranks the heaviest skills and offers to turn them off or remove a duplicate", async () => {
  render(<Wrapper />);
  expect(await screen.findByText("~1.3k tokens")).toBeTruthy();
  const buttons = screen.getAllByRole("button", { name: /^Turn off/ });
  expect(buttons.map((button) => button.getAttribute("aria-label"))).toEqual([
    "Turn off skill-b for Claude Code", "Turn off skill-a for Claude Code",
  ]);
  fireEvent.click(buttons[0]);
  expect(app.setGlobalSkill).toHaveBeenCalledWith(state.skills[1], claude, false);
  expect(screen.getByText(/changelog, release/)).toBeTruthy();
  fireEvent.click(screen.getByLabelText("Remove skill-a at C:\\library\\a"));
  expect(app.removeSkill).toHaveBeenCalledWith(state.skills[0]);
});

it("keeps unsaved text when a save is refused or closing is not confirmed", async () => {
  render(<Wrapper />);
  fireEvent.click(await screen.findByLabelText("Edit skill-a"));
  const editor = await screen.findByLabelText<HTMLTextAreaElement>("SKILL.md text");
  expect(screen.getByText("2.0 KB")).toBeTruthy();
  fireEvent.change(editor, { target: { value: "new" } });
  fireEvent.click(screen.getByLabelText("Close editor"));
  await waitFor(() => expect(confirm).toHaveBeenCalledOnce());
  expect(editor.value).toBe("new");

  answers.save_skill_document = new Error("changed by another program");
  fireEvent.click(screen.getByText("Save"));
  expect((await screen.findByRole("alert")).textContent).toContain("changed by another program");
  expect(editor.value).toBe("new");
  answers.save_skill_document = { ...opened, text: "new", hash: "2" };
  fireEvent.click(screen.getByText("Save"));
  expect(await screen.findByText("No unsaved changes")).toBeTruthy();
  expect(calls("save_skill_document")).toEqual(Array(2).fill({ skillId: "a", text: "new", hash: "1" }));
  expect(refresh).toHaveBeenCalledOnce();
});

it("creates a skill from the form and opens it", async () => {
  answers.create_skill = { ...opened, skillId: "c", skillName: "release-notes", text: "created" };
  render(<Wrapper />);
  fireEvent.click(await screen.findByText("New skill"));
  const form = within(screen.getByRole("dialog", { name: "New skill" }));
  const type = (label: RegExp, value: string) => fireEvent.change(form.getByLabelText(label), { target: { value } });
  type(/^Name/, "Release notes");
  type(/^What does it do/, "Writes notes");
  type(/^Use when/, "asked");
  fireEvent.click(form.getByText("Create skill"));
  expect((await screen.findByLabelText<HTMLTextAreaElement>("SKILL.md text")).value).toBe("created");
  expect(calls("create_skill")).toEqual([
    { name: "Release notes", description: "Writes notes", whenToUse: "asked", instructions: "", category: "" },
  ]);
});
