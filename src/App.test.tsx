// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import type { Agent, AppState, McpConfiguration, Skill } from "./types";

type Arguments = Record<string, unknown>;

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }));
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
  version: null, author: null, compatibility: [], dependencies: [],
});
const ready: AppState = {
  initialized: true, storagePath: "C:\\library", missingStoragePath: null, storageSizeBytes: 0, autoConnect: false,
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
    get_capability_matrix: [],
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

  it("opens every view", async () => {
    render(<App />);
    for (const name of ["Skill Explorer", "Coding Agents", "Shortcuts", "Skill Sources", "Security Center", "MCP Servers", "Capability Explorer", "Settings"]) {
      const labels: Record<string, string> = { "Skill Explorer": "Skills", "Coding Agents": "Agents", "Skill Sources": "Sources", "Security Center": "Security", "Capability Explorer": "Capabilities" };
      fireEvent.click(await screen.findByTitle(labels[name] ?? name));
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
    fireEvent.click(await screen.findByText("+ Import skill"));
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
    render(<App />);
    fireEvent.click(await screen.findByText("Choose library folder"));
    expect(await screen.findByText(/Connected Claude Code. 2 skills moved/)).toBeTruthy();
    expect(calls("set_storage_directory")).toEqual([{ path: "C:\\picked" }]);
    expect(calls("set_auto_connect")).toEqual([{ enabled: true }]);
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
    fireEvent.click(await screen.findByTitle("Capabilities"));
    fireEvent.click(await screen.findByText("Turn off"));
    expect(await screen.findByText("Turn on")).toBeTruthy();
    expect(calls("set_global_skill_enabled")).toEqual([{ agentId: "claude", skillId: "a", enabled: false }]);
  });
});

describe("MCP credentials", () => {
  it("needs a variable name, so the server receives the secret", async () => {
    answers.set_mcp_credential = [mcp("API_KEY")];
    render(<App />);
    fireEvent.click(await screen.findByTitle("MCP Servers"));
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
    fireEvent.click(await screen.findByTitle("MCP Servers"));
    const servers = (await screen.findByText("Servers")).closest("section")!;
    expect(within(servers).queryByText("Store")).toBeNull();
  });
});
