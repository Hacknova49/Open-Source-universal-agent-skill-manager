// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ProjectsView } from "./components/views/ProjectsView";
import { useProjects } from "./hooks/useProjects";
import type { Uasm } from "./hooks/useUasm";
import type { AppState, Skill } from "./types";
import type { ProjectDetails, ProjectSkill, TeamSkill } from "./types/projects";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  confirm: async () => true,
  open: async () => "C:\\work\\app",
  save: async () => null,
}));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));

const pdf: Skill = {
  id: "pdf", name: "pdf", description: "Reads PDF files", category: "Design", path: "C:\\library\\pdf", source: "Local",
  version: null, author: null, compatibility: [], dependencies: [], tags: [],
};
const state: AppState = {
  initialized: true, storagePath: "C:\\library", skillsPath: "C:\\library\\Skills", downloadsPath: "C:\\data\\source-staging", missingStoragePath: null, storageSizeBytes: 0, autoConnect: false,
  agents: [], skills: [pdf],
};
const project = { id: 1, name: "app", path: "C:\\work\\app", missing: false };
const details: ProjectDetails = {
  project,
  folders: [
    { path: ".agents/skills", agentIds: ["codex"], exists: false, problem: null },
    { path: ".claude/skills", agentIds: ["claude"], exists: true, problem: null },
  ],
  skills: [], team: null, technologies: [], suggestions: [],
};
const projectSkill = (status: ProjectSkill["status"]): ProjectSkill => ({
  name: "pdf", description: "", folder: ".claude/skills", directory: "pdf", path: "C:\\work\\app\\.claude\\skills\\pdf",
  status, detail: "", librarySkillId: "pdf",
});
const teamSkill = (name: string, status: TeamSkill["status"], link: string | null): TeamSkill => ({
  name, folder: name, targets: [".claude/skills"], missingTargets: [".claude/skills"], status, detail: "",
  librarySkillId: null, source: "o/r", link,
});

let answers: Record<string, unknown>;
const setError = vi.fn();
const setStatusMessage = vi.fn();
const setStagedSkills = vi.fn();
const refresh = vi.fn(async () => {});
const setBusy = vi.fn();
const app = { busy: "", setStagedSkills, groups: [{ id: 1, name: "Office", skillIds: ["pdf"] }] } as unknown as Uasm;

function Projects() {
  const part = useProjects({ state, view: "projects", setBusy, setError, setStatusMessage, refresh });
  return <ProjectsView part={part} app={app} state={state} />;
}

beforeEach(() => {
  answers = { get_projects: [project], get_project: details };
  vi.clearAllMocks();
  invoke.mockImplementation(async (command: string) => {
    if (!(command in answers)) throw new Error(`Unexpected command: ${command}`);
    return answers[command];
  });
});
afterEach(cleanup);

const calls = (command: string) => invoke.mock.calls.filter(([name]) => name === command).map(([, args]) => args);

describe("project skills", () => {
  it("adds a project and copies a library skill into it", async () => {
    answers.get_projects = [];
    answers.add_project = [project];
    answers.add_skills_to_project = { details: { ...details, skills: [projectSkill("same")] }, changed: 1, notes: [] };
    render(<Projects />);
    const add = await screen.findByText("Add project folder");
    answers.get_projects = [project];
    fireEvent.click(add);
    fireEvent.click(await screen.findByText("Add skills..."));
    const dialog = within(screen.getByRole("dialog"));
    fireEvent.click(dialog.getByText("pdf"));
    fireEvent.click(dialog.getByText("Add to project (1)"));
    expect(await screen.findByText("Same as library")).toBeTruthy();
    expect(calls("add_project")).toEqual([{ path: "C:\\work\\app" }]);
    expect(calls("add_skills_to_project")).toEqual([{ projectId: 1, skillIds: ["pdf"], folders: [".claude/skills"] }]);
  });

  it("shows what differs before the library is changed", async () => {
    answers.get_project = { ...details, skills: [projectSkill("different")] };
    answers.review_project_skill = {
      name: "pdf", folder: ".claude/skills", directory: "pdf", inLibrary: true, hash: "abc", files: [["run.sh", "added"]],
      securityReport: {
        skillId: "x", skillName: "pdf", riskLevel: "high", disclaimer: "",
        findings: [{ category: "Shell commands", severity: "high", file: "run.sh", description: "Deletes files" }],
      },
    };
    answers.save_project_skill_to_library = { details: { ...details, skills: [projectSkill("same")] }, changed: 1, notes: [] };
    render(<Projects />);
    fireEvent.click(await screen.findByText("Compare"));
    expect(await screen.findByText("high risk")).toBeTruthy();
    expect(screen.getByText(/Deletes files/)).toBeTruthy();
    fireEvent.click(screen.getByText("Use project version in library"));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(calls("save_project_skill_to_library")).toEqual([
      { projectId: 1, folder: ".claude/skills", directory: "pdf", reviewedHash: "abc" },
    ]);
    await waitFor(() => expect(refresh).toHaveBeenCalled());
  });

  it("reviews listed skills from GitHub, and searches only after a click", async () => {
    const link = "https://github.com/o/r/tree/HEAD/skills/web";
    const staged = [{ skill: pdf, securityReport: null }];
    const team = { error: null, skills: [teamSkill("notes", "library", null), teamSkill("web", "github", link)] };
    answers.get_project = { ...details, team, technologies: [{ name: "React", file: "package.json", searchTerm: "react" }] };
    answers.install_team_skills = {
      details: { ...details, team: { error: null, skills: [team.skills[1]] }, technologies: [{ name: "React", file: "package.json", searchTerm: "react" }] },
      changed: 1, notes: [],
    };
    answers.preview_github_source = staged;
    answers.search_marketplace = [{ id: "o/r/ui", skillId: "ui", name: "ui", source: "o/r", installs: 5 }];
    answers.preview_marketplace_skill = staged;
    render(<Projects />);
    fireEvent.click(await screen.findByText("Install missing skills (2)"));
    await waitFor(() => expect(setStagedSkills).toHaveBeenCalledWith(staged));
    expect(calls("preview_github_source")).toEqual([{ repositoryUrl: link }]);

    expect(calls("search_marketplace")).toEqual([]);
    fireEvent.click(screen.getByText('Search "react"'));
    fireEvent.click(await screen.findByLabelText("Preview ui from o/r"));
    await waitFor(() => expect(calls("preview_marketplace_skill")).toEqual([{ source: "o/r", skillId: "ui" }]));
    expect(calls("search_marketplace")).toEqual([{ query: "react" }]);
  });
});
