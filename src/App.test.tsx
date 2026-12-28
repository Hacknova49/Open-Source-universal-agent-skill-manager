// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import type { Agent, AppState, McpConfiguration, Skill, SkillUpdate } from "./types";

type Arguments = Record<string, unknown>;

/** Pages used less often are behind "More pages". */
async function findPage(title: string) {
  await screen.findByTitle("Settings");
  if (!screen.queryByTitle(title)) fireEvent.click(screen.getByTitle("More pages"));
  return screen.getByTitle(title);
}

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
const listeners = vi.hoisted(() => new Map<string, (event: { payload: unknown }) => void>());
vi.mock("@tauri-apps/api/event", () => ({
  listen: async (name: string, handler: (event: { payload: unknown }) => void) => {
    listeners.set(name, handler);
    return () => {};
  },
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  confirm: async () => true,
  open: async () => "C:\\picked",
  save: async () => null,
}));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));

const claude: Agent = {
  id: "claude", name: "Claude Code", custom: false, detected: true, detectedBy: "claude.exe",
  leftoverConfig: false, presence: null, configPath: null, skillPath: "C:\\home\\.claude\\skills",
  manualPath: null, nativePath: "C:\\home\\.claude\\skills", usesGlobalDirectory: false, skillCount: 0,
  supportsNativeSkills: true, connected: false, connectionProblem: null, linkStyle: null, copiedSkills: 0,
};
const skill = (id: string): Skill => ({
  id, name: `Skill ${id}`, description: "", category: "Design", path: `C:\\library\\${id}`, source: "Local",
  version: null, author: null, compatibility: [], dependencies: [], tags: [],
});
const ready: AppState = {
  initialized: true, storagePath: "C:\\library", skillsPath: "C:\\library\\Skills", downloadsPath: "C:\\data\\source-staging", missingStoragePath: null, storageSizeBytes: 0, autoConnect: false,
  agents: [claude], skills: [skill("a")],
};
const mcp = (credentialVariable: string | null, remote = false): McpConfiguration => ({
  id: "1", label: "Claude Code", path: "C:\\home\\.claude.json", servers: ["web"], custom: false, error: null,
  serverDetails: [{
    name: "web", status: "", tools: [], permissions: [], duplicate: false, compatibleAgents: [],
    credentialStored: credentialVariable !== null, credentialVariable, remote, command: "npx", args: [],
  }],
});

let answers: Record<string, unknown>;

beforeEach(() => {
  answers = {
    get_app_state: ready,
    get_shortcut_settings: {
      launcherAccelerator: "", launcherRegistered: true, defaultAgentId: "claude", skillShortcuts: [], skillAgentTargets: {},
    },
    get_skill_sources: [],
    get_github_auth_status: { tokenStored: false },
    get_security_reports: [],
    get_start_at_login: false,
    get_capability_matrix: [],
    get_presets: [],
    get_activity: [],
    get_projects: [],
    get_git_backup_status: { gitAvailable: true, url: null, automatic: false, lastSync: null, lastError: null, pendingChanges: 0, items: [] },
    get_git_backup_history: [],
    get_skill_health: { agents: [], overlaps: [], skills: [] },
    get_cli_status: { path: "C:\\UASM\\uasm-cli.exe", exists: true, skill: "missing" },
    get_mcp_configurations: [mcp(null)],
    get_active_agent: { application: "", agentId: null, agentName: null, project: null },
  };
  invoke.mockReset();
  invoke.mockImplementation(async (command: string, args?: Arguments) => {
    if (!(command in answers)) throw new Error(`Unexpected command: ${command}`);
    const answer = answers[command];
    return typeof answer === "function" ? answer(args) : answer;
  });
});
afterEach(cleanup);

const calls = (command: string) => invoke.mock.calls.filter(([name]) => name === command).map(([, args]) => args);

describe("starting the app", () => {
  it("asks for a library on the first run", async () => {
    answers.get_app_state = { ...ready, initialized: false, storagePath: null };
    render(<App />);
    expect(await screen.findByText("Choose where to keep your skills")).toBeTruthy();
  });

  it("offers to try again when the library is missing", async () => {
    answers.get_app_state = { ...ready, initialized: false, storagePath: null, missingStoragePath: "E:\\Skills" };
    render(<App />);
    expect(await screen.findByText("E:\\Skills")).toBeTruthy();
    answers.get_app_state = ready;
    fireEvent.click(screen.getByText("Try again"));
    expect(await screen.findByRole("heading", { name: "Dashboard" })).toBeTruthy();
  });

  it("switches between dark and light", async () => {
    render(<App />);
    fireEvent.click(await screen.findByLabelText("Use dark mode"));
    expect(document.documentElement.dataset.theme).toBe("dark");
    fireEvent.click(screen.getByTitle("Settings"));
    fireEvent.click(screen.getByRole("button", { name: "Light" }));
    expect(document.documentElement.dataset.theme).toBe("light");
  });

  it("opens every view", async () => {
    render(<App />);
    for (const name of ["Skill Explorer", "Presets", "Skill Health", "Project Skills", "Git Backup", "Coding Agents", "Shortcuts", "Skill Sources", "Security Center", "MCP Servers", "Capability Explorer", "Settings"]) {
      const labels: Record<string, string> = { "Skill Explorer": "Skills", "Coding Agents": "Agents", "Skill Sources": "Sources", "Security Center": "Security", "Skill Health": "Health", "Project Skills": "Projects", "Capability Explorer": "Capabilities" };
      fireEvent.click(await findPage(labels[name] ?? name));
      expect(screen.getByRole("heading", { level: 1, name })).toBeTruthy();
    }
  });
});

describe("getting skills to agents", () => {
  it("offers to sync a skill right after installing it", async () => {
    const report = { skillId: "b", skillName: "Skill b", riskLevel: "low", findings: [], disclaimer: "" };
    answers.preview_local_skill = [{ skill: { ...skill("b"), path: "C:\\staged\\b" }, securityReport: report }];
    answers.install_staged_skill = [skill("a"), skill("b")];
    answers.sync_skill = [claude];
    render(<App />);
    fireEvent.click(await screen.findByText("Import skill"));
    fireEvent.click(await screen.findByText("Install reviewed skill"));
    fireEvent.click(await screen.findByText("Sync skill"));
    await waitFor(() => expect(calls("sync_skill")).toEqual([
      { skillPath: "C:\\library\\b", agentIds: ["claude"], mode: "copy" },
    ]));
  });

  it("switches agents from the global directory to their own folder", async () => {
    answers.get_app_state = { ...ready, agents: [{ ...claude, usesGlobalDirectory: true, skillPath: "C:\\library" }] };
    answers.set_agent_skill_directory = () => {
      answers.get_app_state = ready;
      return [claude];
    };
    render(<App />);
    fireEvent.click(await screen.findByText("Use their own folders"));
    await waitFor(() => expect(screen.queryByText("Use their own folders")).toBeNull());
    expect(calls("set_agent_skill_directory")).toEqual([{ agentId: "claude", path: claude.nativePath }]);
  });
});

describe("the global directory", () => {
  it("connects every agent after a new user only chooses the folder", async () => {
    answers.get_app_state = { ...ready, initialized: false, storagePath: null };
    answers.set_storage_directory = () => {
      answers.get_app_state = ready;
      return ready;
    };
    answers.set_auto_connect = { connected: ["Claude Code"], added: 2, replaced: 0, unchanged: 0, freedBytes: 0, backupPath: null, backupBytes: 0, warnings: [] };
    answers.set_start_at_login = true;
    render(<App />);
    expect(await screen.findByLabelText(/Start UASM when I sign in/)).toBeTruthy();
    fireEvent.click(await screen.findByText("Choose library folder"));
    expect(await screen.findByText(/Connected Claude Code. 2 skills moved/)).toBeTruthy();
    expect(calls("set_storage_directory")).toEqual([{ path: "C:\\picked" }]);
    expect(calls("set_auto_connect")).toEqual([{ enabled: true }]);
    expect(calls("set_start_at_login")).toEqual([{ enabled: true }]);
  });

  it("turns starting at sign-in on and off in the settings", async () => {
    answers.set_start_at_login = (args: Arguments) => args.enabled;
    render(<App />);
    fireEvent.click(await screen.findByTitle("Settings"));
    fireEvent.click(await screen.findByRole("switch", { name: "Start at sign-in", checked: false }));
    fireEvent.click(await screen.findByRole("switch", { name: "Start at sign-in", checked: true }));
    await waitFor(() => expect(calls("set_start_at_login")).toEqual([{ enabled: true }, { enabled: false }]));
  });

  const connected: Agent = { ...claude, connected: true, usesGlobalDirectory: true, linkStyle: "mirror", skillPath: "C:\\library\\Agents\\claude" };

  it("shows what connecting an agent does, then connects it", async () => {
    answers.preview_global_switch = {
      librarySkills: 1, duplicateBytes: 0,
      agents: [{
        agentId: "claude", agentName: "Claude Code", ownPath: claude.nativePath, viewPath: connected.skillPath,
        skills: [{ folder: "pdf", name: "pdf", action: "replace", bytes: 10 }], otherEntries: 0, bytes: 10, blocked: null,
      }],
    };
    answers.connect_agents_to_global = () => {
      answers.get_app_state = { ...ready, agents: [connected] };
      return { connected: ["Claude Code"], added: 0, replaced: 1, unchanged: 0, freedBytes: 0, backupPath: null, backupBytes: 0, warnings: [] };
    };
    render(<App />);
    fireEvent.click(await screen.findByText("Connect to global directory"));
    expect(await screen.findByText(/1 replace the library copy/)).toBeTruthy();
    fireEvent.click(screen.getByText("Connect 1 agent"));
    expect(await screen.findByText(/Connected Claude Code/)).toBeTruthy();
    expect(calls("connect_agents_to_global")).toEqual([
      { agentIds: ["claude"], importSkills: true, shareAll: true, keepBackup: true },
    ]);
    await waitFor(() => expect(screen.queryByText("Connect to global directory")).toBeNull());
  });

  it("turns a skill off for one connected agent", async () => {
    const entry = { skillId: "a", skillName: "Skill a", agentId: "claude", agentName: "Claude Code", status: "enabled", managed: false, connected: true, detail: "" };
    answers.get_app_state = { ...ready, agents: [connected] };
    answers.get_capability_matrix = [entry];
    answers.set_global_skill_enabled = [{ ...entry, status: "available" }];
    render(<App />);
    fireEvent.click(await findPage("Capabilities"));
    fireEvent.click(await screen.findByRole("switch", { name: "Skill a for Claude Code", checked: true }));
    expect(await screen.findByRole("switch", { name: "Skill a for Claude Code", checked: false })).toBeTruthy();
    expect(calls("set_global_skill_enabled")).toEqual([{ agentId: "claude", skillId: "a", enabled: false }]);
  });
});

describe("finding, updating and grouping skills", () => {
  const report = (riskLevel: string) => ({ skillId: "x", skillName: "x", riskLevel, findings: [], disclaimer: "" });

  it("previews a marketplace skill before it can be installed", async () => {
    answers.search_marketplace = [
      { id: "o/r/pdf", skillId: "pdf", name: "pdf", source: "o/r", installs: 5 },
      { id: "o/r/a", skillId: "a", name: "Skill a", source: "o/r", installs: 1 },
    ];
    answers.get_app_state = { ...ready, skills: [{ ...skill("a"), source: "github.com/o/r" }] };
    answers.preview_marketplace_skill = [{ skill: { ...skill("pdf"), path: "C:\\staged\\pdf" }, securityReport: report("medium") }];
    answers.read_skill_document = "<b>instructions</b>";
    render(<App />);
    fireEvent.click(await screen.findByTitle("Sources"));
    fireEvent.change(await screen.findByLabelText("Search the marketplace"), { target: { value: "pdf" } });
    fireEvent.click(screen.getByText("Search"));
    fireEvent.click(await screen.findByLabelText("Preview pdf from o/r"));
    expect(await screen.findByText("Install reviewed skill")).toBeTruthy();
    expect(screen.getByText("In library")).toBeTruthy();
    expect(calls("preview_marketplace_skill")).toEqual([{ source: "o/r", skillId: "pdf" }]);
    fireEvent.click(screen.getByText("Read SKILL.md"));
    expect(await screen.findByText("<b>instructions</b>")).toBeTruthy();
    expect(calls("read_skill_document")).toEqual([{ skillPath: "C:\\staged\\pdf" }]);
  });

  it("updates edited and risky skills only one by one", async () => {
    const update = (id: string, more: Partial<SkillUpdate> = {}): SkillUpdate => ({
      skillId: id, skillName: `Skill ${id}`, source: "o/r", status: "update", detail: "", localChanges: false,
      files: [["SKILL.md", "changed"]], securityReport: report("low"), ...more,
    });
    answers.check_skill_updates = [
      update("a"), update("b"), update("edited", { localChanges: true }), update("risky", { securityReport: report("high") }),
    ];
    answers.apply_skill_update = ready.skills;
    render(<App />);
    fireEvent.click(await screen.findByTitle("Skills"));
    fireEvent.click(await screen.findByText("Check for updates"));
    fireEvent.click(await screen.findByText("Update 2 skills without edits or high risk"));
    expect(await screen.findByText("2 updates available")).toBeTruthy();
    fireEvent.click(screen.getByLabelText("Update Skill edited"));
    expect(await screen.findByText("1 update available")).toBeTruthy();
    expect(calls("apply_skill_update")).toEqual([
      { skillId: "a", replaceLocalChanges: false },
      { skillId: "b", replaceLocalChanges: false },
      { skillId: "edited", replaceLocalChanges: true },
    ]);
  });

  it("creates a preset and turns it on for an agent", async () => {
    const entry = { skillId: "a", skillName: "Skill a", agentId: "claude", agentName: "Claude Code", status: "available", managed: false, connected: true, detail: "" };
    answers.get_app_state = { ...ready, agents: [{ ...claude, connected: true, usesGlobalDirectory: true }] };
    answers.get_capability_matrix = [entry];
    answers.save_preset = [{ id: 1, name: "Work", skillIds: ["a"] }];
    answers.apply_preset = [{ ...entry, status: "enabled" }];
    render(<App />);
    fireEvent.click(await findPage("Presets"));
    fireEvent.click(await screen.findByText("New preset"));
    fireEvent.change(screen.getByLabelText("Preset name"), { target: { value: "Work" } });
    fireEvent.click(within(screen.getByRole("dialog")).getByText("Skill a"));
    fireEvent.click(screen.getByText("Save preset (1)"));
    expect(await screen.findByText("0 of 1 on")).toBeTruthy();
    fireEvent.click(screen.getByLabelText("Turn on Work for Claude Code"));
    expect(await screen.findByText("1 of 1 on")).toBeTruthy();
    expect(calls("save_preset")).toEqual([{ id: null, name: "Work", skillIds: ["a"] }]);
    expect(calls("apply_preset")).toEqual([{ id: 1, agentIds: ["claude"], mode: "add" }]);
  });
});

describe("skill cards", () => {
  it("adds and removes tags of a skill", async () => {
    const tagged = { ...skill("a"), tags: ["old"] };
    answers.get_app_state = { ...ready, skills: [tagged, { ...skill("b"), tags: ["docs"] }] };
    answers.set_skill_tags = (args: Arguments) => [{ ...tagged, tags: args.tags as string[] }];
    render(<App />);
    fireEvent.click(await screen.findByTitle("Skills"));
    fireEvent.click(await screen.findByLabelText("Edit tags of Skill a"));
    const dialog = within(screen.getByRole("dialog"));
    fireEvent.click(dialog.getByLabelText("Remove tag old"));
    fireEvent.click(dialog.getByLabelText("Add tag docs"));
    fireEvent.change(dialog.getByLabelText("New tag"), { target: { value: "#security, Docs," } });
    fireEvent.change(dialog.getByLabelText("New tag"), { target: { value: "not entered yet" } });
    fireEvent.click(dialog.getByText("Save tags"));
    expect(await screen.findByTitle("Show skills tagged security")).toBeTruthy();
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(calls("set_skill_tags")).toEqual([{ skillId: "a", tags: ["docs", "security", "not entered yet"] }]);
  });

  it("shows the logos of the agents that have the skill, and turns it on for others", async () => {
    const entry = (agentId: string, status: string) => ({ skillId: "a", skillName: "Skill a", agentId, agentName: agentId, status, managed: false, connected: true, detail: "" });
    const connected = { ...claude, connected: true, usesGlobalDirectory: true };
    answers.get_app_state = { ...ready, agents: [connected, { ...connected, id: "gemini", name: "Gemini CLI" }] };
    answers.get_capability_matrix = [entry("claude", "enabled"), entry("gemini", "available")];
    answers.set_global_skill_enabled = [entry("claude", "enabled"), entry("gemini", "enabled")];
    render(<App />);
    fireEvent.click(await screen.findByTitle("Skills"));
    expect(await screen.findByRole("img", { name: "Claude Code" })).toBeTruthy();
    expect(screen.queryByRole("img", { name: "Gemini CLI" })).toBeNull();
    fireEvent.click(screen.getByLabelText("Add Skill a to an agent"));
    fireEvent.click(screen.getByText("Turn on for Gemini CLI"));
    expect(await screen.findByRole("img", { name: "Gemini CLI" })).toBeTruthy();
    expect(screen.queryByLabelText("Add Skill a to an agent")).toBeNull();
  });
});

describe("installing several skills", () => {
  const staged = (id: string, riskLevel: string) => ({ skill: { ...skill(id), path: `C:\\staged\\${id}` }, securityReport: { skillId: id, skillName: id, riskLevel, findings: [], disclaimer: "" } });

  it("can skip high-risk skills, and synchronizes the others together", async () => {
    answers.preview_local_skill = [staged("b", "low"), staged("c", "medium"), staged("d", "high")];
    answers.install_staged_skills = { skills: [skill("a"), skill("b"), skill("c")], installed: ["b", "c"], unchanged: 0, failed: [] };
    answers.sync_skill = [claude];
    render(<App />);
    fireEvent.click(await screen.findByText("Import skill"));
    expect(await screen.findByText("Install all (3)")).toBeTruthy();
    fireEvent.click(screen.getByText("Install without high risk (2)"));
    fireEvent.click(await screen.findByText("Sync skills"));
    await waitFor(() => expect(calls("sync_skill")).toHaveLength(2));
    expect(calls("install_staged_skills")).toEqual([{ stagedPaths: ["C:\\staged\\b", "C:\\staged\\c"] }]);
    // The skill that was skipped is still there to review.
    expect(screen.getByLabelText("Read SKILL.md of Skill d")).toBeTruthy();
  });

  it("says which skills could not be installed", async () => {
    answers.preview_local_skill = [staged("a", "low"), staged("b", "low")];
    answers.install_staged_skills = { skills: [skill("a"), skill("b")], installed: ["b"], unchanged: 0, failed: [{ path: "C:\\staged\\a", name: "a", error: "already exists" }] };
    render(<App />);
    fireEvent.click(await screen.findByText("Import skill"));
    fireEvent.click(await screen.findByText("Install all (2)"));
    expect(await screen.findByText(/a: already exists/)).toBeTruthy();
    expect(screen.getByLabelText("Read SKILL.md of Skill a")).toBeTruthy();
    expect(screen.queryByLabelText("Read SKILL.md of Skill b")).toBeNull();
  });
});

describe("MCP credentials", () => {
  it("needs a variable name, so the server receives the secret", async () => {
    answers.set_mcp_credential = [mcp("API_KEY")];
    render(<App />);
    fireEvent.click(await findPage("MCP Servers"));
    const store = await screen.findByText<HTMLButtonElement>("Store");
    fireEvent.change(screen.getByLabelText("Credential for web"), { target: { value: "secret" } });
    expect(store.disabled).toBe(true);
    fireEvent.change(screen.getByLabelText("Environment variable for web"), { target: { value: "API_KEY" } });
    fireEvent.click(store);
    expect(await screen.findByText(/Passed to the server as API_KEY/)).toBeTruthy();
    expect(calls("set_mcp_credential")).toEqual([
      { path: "C:\\home\\.claude.json", serverName: "web", variable: "API_KEY", secret: "secret" },
    ]);
  });

  it("is not offered for servers that connect to a URL", async () => {
    answers.get_mcp_configurations = [mcp(null, true)];
    render(<App />);
    fireEvent.click(await findPage("MCP Servers"));
    const servers = (await screen.findByText("Servers")).closest("section")!;
    expect(within(servers).queryByText("Store")).toBeNull();
  });
});

describe("downloading skills", () => {
  const send = (payload: unknown) => act(() => listeners.get("uasm://download-progress")!({ payload }));

  it("shows how much has been downloaded, then where it is stored", async () => {
    answers.get_skill_sources = [{ id: "tree", name: "Tree", url: "https://github.com/a/b", description: "", category: "", builtIn: true }];
    let finish = (_: unknown) => {};
    answers.preview_github_source = () => new Promise((resolve) => { finish = resolve; });
    render(<App />);
    fireEvent.click(await findPage("Sources"));
    fireEvent.click(await screen.findByLabelText("Preview Tree"));

    send({ phase: "download", done: 3 * 1024 * 1024, total: null });
    expect(screen.getByText("3.0 MB downloaded")).toBeTruthy();
    send({ phase: "download", done: 1024 * 1024, total: 4 * 1024 * 1024 });
    expect(screen.getByText("1.0 MB of 4.0 MB downloaded (25%)")).toBeTruthy();
    send({ phase: "extract", done: 5, total: 9 });
    expect(screen.getByText("Extracting 5 of 9 files")).toBeTruthy();

    const securityReport = { skillId: "", skillName: "", riskLevel: "low", findings: [], disclaimer: "" };
    finish(Array.from({ length: 150 }, (_, index) => ({ skill: skill(`n${index}`), securityReport })));
    expect(await screen.findByText(/Showing 100 of 150 skills/)).toBeTruthy();
    expect(screen.queryByText(/Extracting/)).toBeNull();
    expect(screen.getByText(/C:\\data\\source-staging/)).toBeTruthy();
    fireEvent.change(screen.getByLabelText("Search downloaded skills"), { target: { value: "n149" } });
    expect(screen.getByLabelText("Read SKILL.md of Skill n149")).toBeTruthy();
  });
});

describe("reviewing findings", () => {
  it("shows a repeated finding once, with its files, and the most severe first", async () => {
    const network = { category: "External network", severity: "medium", description: "References URLs." };
    const findings = [
      { ...network, file: "a.md" }, { ...network, file: "b.csv" }, { ...network, file: "c.json" },
      { category: "Shell commands", severity: "high", description: "Deletes files.", file: "run.sh" },
    ];
    answers.preview_local_skill = [{ skill: skill("b"), securityReport: { skillId: "b", skillName: "Skill b", riskLevel: "high", findings, disclaimer: "" } }];
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: "Import skill" }));
    expect(await screen.findAllByText("External network")).toHaveLength(1);
    expect(screen.getByText("3 files").closest("details")!.textContent).toContain("b.csv");
    const order = screen.getByText("Shell commands").compareDocumentPosition(screen.getByText("External network"));
    expect(order & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });
});
