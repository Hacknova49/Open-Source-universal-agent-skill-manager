import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import "./App.css";

type Agent = {
  id: string;
  name: string;
  custom: boolean;
  detected: boolean;
  executableFound: boolean;
  configPath: string | null;
  skillPath: string | null;
  manualPath: string | null;
  skillCount: number;
  supportsNativeSkills: boolean;
};

type Skill = {
  id: string;
  name: string;
  description: string;
  category: string;
  path: string;
  source: string;
  version: string | null;
  author: string | null;
  compatibility: string[];
  dependencies: string[];
};

type AppState = {
  initialized: boolean;
  storagePath: string | null;
  storageSizeBytes: number;
  agents: Agent[];
  skills: Skill[];
};

type View = "dashboard" | "skills" | "agents" | "shortcuts" | "sources" | "security" | "mcp" | "capabilities" | "settings";

type SkillShortcut = {
  skillId: string;
  accelerator: string;
  registered: boolean;
};

type ShortcutSettings = {
  launcherAccelerator: string;
  launcherRegistered: boolean;
  defaultAgentId: string;
  skillShortcuts: SkillShortcut[];
  skillAgentTargets: Record<string, string>;
};

type SkillSource = {
  id: string;
  name: string;
  url: string;
  description: string;
  category: string;
  builtIn: boolean;
};

type GitHubAuthStatus = {
  tokenStored: boolean;
};

type SecurityFinding = {
  category: string;
  severity: string;
  file: string;
  description: string;
};

type SecurityReport = {
  skillId: string;
  skillName: string;
  riskLevel: string;
  findings: SecurityFinding[];
  disclaimer: string;
};

type StagedSkill = {
  skill: Skill;
  securityReport: SecurityReport;
};

type McpConfiguration = {
  id: string;
  label: string;
  path: string;
  servers: string[];
  serverDetails: McpServerDetail[];
  custom: boolean;
  error: string | null;
};

type McpServerDetail = {
  name: string;
  status: string;
  tools: string[];
  permissions: string[];
  duplicate: boolean;
  compatibleAgents: string[];
  credentialStored: boolean;
};

type CapabilityEntry = {
  skillId: string;
  skillName: string;
  agentId: string;
  agentName: string;
  status: string;
  managed: boolean;
  detail: string;
};

type ActiveAgent = {
  application: string;
  agentId: string | null;
  agentName: string | null;
  project: string | null;
};

function formatBytes(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let value = bytes / 1024;
  let unitIndex = 0;
  while (value >= 1024 && unitIndex < units.length - 1) {
    value /= 1024;
    unitIndex += 1;
  }
  return `${value.toFixed(1)} ${units[unitIndex]}`;
}

function App() {
  const [state, setState] = useState<AppState | null>(null);
  const [view, setView] = useState<View>("dashboard");
  const [search, setSearch] = useState("");
  const [category, setCategory] = useState("All");
  const [skillSort, setSkillSort] = useState<"name" | "category" | "version">("name");
  const [skillLayout, setSkillLayout] = useState<"grid" | "list">("grid");
  const [busy, setBusy] = useState("");
  const [error, setError] = useState("");
  const [selectedSkill, setSelectedSkill] = useState<Skill | null>(null);
  const [selectedSkillIds, setSelectedSkillIds] = useState<string[]>([]);
  const [selectedAgents, setSelectedAgents] = useState<string[]>([]);
  const [syncMode, setSyncMode] = useState<"copy" | "link">("copy");
  const [shortcutSettings, setShortcutSettings] = useState<ShortcutSettings | null>(null);
  const [defaultAgentDraft, setDefaultAgentDraft] = useState("");
  const [launcherOpen, setLauncherOpen] = useState(false);
  const [launcherSkillId, setLauncherSkillId] = useState("");
  const [launcherAgentId, setLauncherAgentId] = useState("");
  const [launcherQuery, setLauncherQuery] = useState("");
  const [shortcutDrafts, setShortcutDrafts] = useState<Record<string, string>>({});
  const [launcherShortcutDraft, setLauncherShortcutDraft] = useState("");
  const [statusMessage, setStatusMessage] = useState("");
  const [sources, setSources] = useState<SkillSource[]>([]);
  const [sourceName, setSourceName] = useState("");
  const [sourceUrl, setSourceUrl] = useState("");
  const [sourceDescription, setSourceDescription] = useState("");
  const [sourceCategory, setSourceCategory] = useState("Community");
  const [githubTokenDraft, setGithubTokenDraft] = useState("");
  const [githubAuthStatus, setGithubAuthStatus] = useState<GitHubAuthStatus>({ tokenStored: false });
  const [securityReports, setSecurityReports] = useState<SecurityReport[]>([]);
  const [activeSecurityReport, setActiveSecurityReport] = useState<SecurityReport | null>(null);
  const [metadataSkill, setMetadataSkill] = useState<Skill | null>(null);
  const [stagedSkills, setStagedSkills] = useState<StagedSkill[]>([]);
  const [mcpConfigurations, setMcpConfigurations] = useState<McpConfiguration[]>([]);
  const [selectedMcpPath, setSelectedMcpPath] = useState("");
  const [mcpName, setMcpName] = useState("");
  const [mcpCommand, setMcpCommand] = useState("");
  const [mcpArgs, setMcpArgs] = useState("");
  const [editingMcpName, setEditingMcpName] = useState("");
  const [mcpSecret, setMcpSecret] = useState("");
  const [capabilities, setCapabilities] = useState<CapabilityEntry[]>([]);
  const [activeAgent, setActiveAgent] = useState<ActiveAgent | null>(null);

  async function refresh() {
    const next = await invoke<AppState>("get_app_state");
    setState(next);
    const shortcuts = await invoke<ShortcutSettings>("get_shortcut_settings");
    setShortcutSettings(shortcuts);
    setLauncherShortcutDraft(shortcuts.launcherAccelerator);
    setDefaultAgentDraft(shortcuts.defaultAgentId);
    setSources(await invoke<SkillSource[]>("get_skill_sources"));
    try {
      setGithubAuthStatus(await invoke<GitHubAuthStatus>("get_github_auth_status"));
    } catch (reason) {
      setError(String(reason));
    }
    if (next.initialized) {
      setSecurityReports(await invoke<SecurityReport[]>("get_security_reports"));
      setCapabilities(await invoke<CapabilityEntry[]>("get_capability_matrix"));
    }
    const configs = await invoke<McpConfiguration[]>("get_mcp_configurations");
    setMcpConfigurations(configs);
    setSelectedMcpPath((current) => current || configs[0]?.path || "");
    setActiveAgent(await invoke<ActiveAgent>("get_active_agent"));
  }

  async function createBackup() {
    setBusy("Creating skill backup...");
    setError("");
    try {
      const path = await invoke<string>("create_storage_backup");
      setStatusMessage(`Backup created at ${path}`);
      await refresh();
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  async function restoreBackup() {
    const selected = await open({ directory: true, multiple: false, title: "Select a UASM backup folder" });
    if (typeof selected !== "string") return;
    if (!window.confirm("Restore skills from this backup? Existing skills will not be overwritten.")) return;
    setBusy("Restoring backup...");
    setError("");
    try {
      const next = await invoke<AppState>("restore_storage_backup", { backupPath: selected });
      setState(next);
      setCapabilities(await invoke<CapabilityEntry[]>("get_capability_matrix"));
      setStatusMessage("Backup restored.");
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  async function registerMcpConfig() {
    const selected = await open({
      directory: false,
      multiple: false,
      title: "Select an existing MCP configuration",
      filters: [{ name: "MCP configuration", extensions: ["json", "toml"] }],
    });
    if (typeof selected !== "string") return;
    setError("");
    try {
      const configs = await invoke<McpConfiguration[]>("register_mcp_configuration", { path: selected, label: "" });
      setMcpConfigurations(configs);
      setSelectedMcpPath(selected);
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function addMcpServer() {
    if (!selectedMcpPath || !mcpName.trim() || !mcpCommand.trim()) return;
    const args = mcpArgs.split(/\r?\n/).map((arg) => arg.trim()).filter(Boolean);
    setError("");
    try {
      const configs = await invoke<McpConfiguration[]>("add_mcp_server", {
        path: selectedMcpPath,
        name: mcpName.trim(),
        command: mcpCommand.trim(),
        args,
      });
      setMcpConfigurations(configs);
      setMcpName("");
      setMcpCommand("");
      setMcpArgs("");
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function updateMcpServer() {
    if (!selectedMcpPath || !editingMcpName || !mcpCommand.trim()) return;
    const args = mcpArgs.split(/\r?\n/).map((arg) => arg.trim()).filter(Boolean);
    setError("");
    try {
      const configs = await invoke<McpConfiguration[]>("update_mcp_server", {
        path: selectedMcpPath,
        name: editingMcpName,
        command: mcpCommand.trim(),
        args,
      });
      setMcpConfigurations(configs);
      setEditingMcpName("");
      setMcpCommand("");
      setMcpArgs("");
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function removeMcpServer(name: string) {
    if (!selectedMcpPath || !window.confirm(`Remove MCP server "${name}" from this configuration?`)) return;
    setError("");
    try {
      setMcpConfigurations(await invoke<McpConfiguration[]>("remove_mcp_server", { path: selectedMcpPath, name }));
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function storeMcpCredential(name: string) {
    if (!selectedMcpPath || !mcpSecret) return;
    setError("");
    try {
      setMcpConfigurations(await invoke<McpConfiguration[]>("set_mcp_credential", {
        path: selectedMcpPath,
        serverName: name,
        secret: mcpSecret,
      }));
      setMcpSecret("");
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function removeMcpCredential(name: string) {
    if (!selectedMcpPath) return;
    setError("");
    try {
      setMcpConfigurations(await invoke<McpConfiguration[]>("delete_mcp_credential", {
        path: selectedMcpPath,
        serverName: name,
      }));
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function forgetMcpConfig(config: McpConfiguration) {
    if (!config.custom || !window.confirm(`Stop showing "${config.label}" in UASM? The configuration file will not be deleted.`)) return;
    setError("");
    try {
      const configs = await invoke<McpConfiguration[]>("forget_mcp_configuration", { path: config.path });
      setMcpConfigurations(configs);
      setSelectedMcpPath(configs[0]?.path ?? "");
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function addSource() {
    setError("");
    try {
      setSources(await invoke<SkillSource[]>("add_skill_source", {
        name: sourceName,
        url: sourceUrl,
        description: sourceDescription,
        category: sourceCategory,
      }));
      setSourceName("");
      setSourceUrl("");
      setSourceDescription("");
      setSourceCategory("Community");
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function removeSource(source: SkillSource) {
    setError("");
    try {
      setSources(await invoke<SkillSource[]>("remove_skill_source", { sourceId: source.id }));
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function inspectSkill(skill: Skill) {
    setBusy(`Inspecting ${skill.name}...`);
    setError("");
    try {
      const report = await invoke<SecurityReport>("inspect_skill", { skillId: skill.id });
      setSecurityReports((current) => [...current.filter((item) => item.skillId !== report.skillId), report]);
      setActiveSecurityReport(report);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  async function previewSource(source: SkillSource) {
    if (!source.url.includes("github.com")) {
      try {
        await openUrl(source.url);
      } catch (reason) {
        setError(String(reason));
      }
      return;
    }
    setBusy(`Inspecting ${source.name}...`);
    setError("");
    try {
      const staged = await invoke<StagedSkill[]>("preview_github_source", { repositoryUrl: source.url });
      setStagedSkills(staged);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  async function previewCustomRepository() {
    setBusy("Downloading and inspecting repository...");
    setError("");
    try {
      const staged = await invoke<StagedSkill[]>("preview_github_source", { repositoryUrl: sourceUrl });
      setStagedSkills(staged);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  async function installStagedSkill(item: StagedSkill) {
    if (!window.confirm(`Install "${item.skill.name}" from the inspected repository? Review the findings before continuing.`)) return;
    setBusy(`Installing ${item.skill.name}...`);
    setError("");
    try {
      const skills = await invoke<Skill[]>("install_staged_skill", { stagedPath: item.skill.path });
      setState((current) => current ? { ...current, skills } : current);
      setStagedSkills((current) => current.filter((entry) => entry.skill.path !== item.skill.path));
      setSecurityReports(await invoke<SecurityReport[]>("get_security_reports"));
      setCapabilities(await invoke<CapabilityEntry[]>("get_capability_matrix"));
      setView("skills");
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  useEffect(() => {
    refresh().catch((reason) => setError(String(reason)));
    let unlisten: (() => void) | undefined;
    let unlistenStorage: (() => void) | undefined;
    let refreshTimer: number | undefined;
    listen<string>("uasm://launcher-open", async (event) => {
      setLauncherSkillId(event.payload);
      const current = await invoke<AppState>("get_app_state");
      const shortcuts = await invoke<ShortcutSettings>("get_shortcut_settings");
      setState(current);
      setShortcutSettings(shortcuts);
      setDefaultAgentDraft(shortcuts.defaultAgentId);
      const preferredAgentId = shortcuts.skillAgentTargets[event.payload] || shortcuts.defaultAgentId;
      const detected = await invoke<ActiveAgent>("get_active_agent");
      setActiveAgent(detected);
      setLauncherAgentId(
        current.agents.find((agent) => agent.id === preferredAgentId)?.id ??
        current.agents.find((agent) => agent.id === detected.agentId)?.id ??
        current.agents.find((agent) => agent.detected)?.id ??
        ""
      );
      setLauncherQuery("");
      setLauncherOpen(true);
    }).then((stop) => { unlisten = stop; }).catch((reason) => setError(String(reason)));
    listen("uasm://storage-changed", () => {
      if (refreshTimer !== undefined) window.clearTimeout(refreshTimer);
      refreshTimer = window.setTimeout(() => {
        refresh().catch((reason) => setError(String(reason)));
      }, 200);
    }).then((stop) => { unlistenStorage = stop; }).catch((reason) => setError(String(reason)));
    return () => {
      unlisten?.();
      unlistenStorage?.();
      if (refreshTimer !== undefined) window.clearTimeout(refreshTimer);
    };
  }, []);

  async function chooseStorage() {
    if (state?.initialized && !window.confirm("Choose a destination for the central library? UASM will copy managed skills and keep the old files in place.")) return;
    const result = await open({ directory: true, multiple: false, title: "Choose central skill storage" });
    if (typeof result !== "string") return;
    setBusy("Setting up storage...");
    setError("");
    try {
      const command = state?.initialized ? "move_storage_directory" : "set_storage_directory";
      const next = await invoke<AppState>(command, { path: result });
      setState(next);
      setCapabilities(await invoke<CapabilityEntry[]>("get_capability_matrix"));
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  async function importSkill() {
    const result = await open({ directory: true, multiple: false, title: "Select a skill folder" });
    if (typeof result !== "string") return;
    setBusy("Inspecting skill...");
    setError("");
    try {
      const staged = await invoke<StagedSkill[]>("preview_local_skill", { sourcePath: result });
      setStagedSkills(staged);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  async function importZipFile() {
    const result = await open({
      directory: false,
      multiple: false,
      title: "Select a skill ZIP archive",
      filters: [{ name: "ZIP archive", extensions: ["zip"] }],
    });
    if (typeof result !== "string") return;
    setBusy("Inspecting local skill archive...");
    setError("");
    try {
      setStagedSkills(await invoke<StagedSkill[]>("preview_local_archive", { sourcePath: result }));
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  async function importZipUrl() {
    const url = window.prompt("Enter a ZIP archive URL containing SKILL.md:");
    if (!url?.trim()) return;
    setBusy("Downloading and inspecting skill archive...");
    setError("");
    try {
      const staged = await invoke<StagedSkill[]>("preview_skill_archive", { url: url.trim() });
      setStagedSkills(staged);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  async function saveGitHubToken() {
    setBusy("Saving GitHub token securely...");
    setError("");
    try {
      setGithubAuthStatus(await invoke<GitHubAuthStatus>("set_github_token", { token: githubTokenDraft }));
      setGithubTokenDraft("");
      setStatusMessage("GitHub token saved in the operating system credential store.");
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  async function removeGitHubToken() {
    setBusy("Removing GitHub token...");
    setError("");
    try {
      setGithubAuthStatus(await invoke<GitHubAuthStatus>("delete_github_token"));
      setStatusMessage("GitHub token removed from the operating system credential store.");
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  async function exportSkills(skills: Skill[]) {
    if (skills.length === 0) return;
    const filename = skills.length === 1
      ? `${skills[0].name.replace(/[\\/:*?"<>|]/g, "-")}.zip`
      : `${skills.length}-skills.zip`;
    const destination = await save({
      defaultPath: filename,
      filters: [{ name: "ZIP archive", extensions: ["zip"] }],
    });
    if (!destination) return;
    setBusy(`Exporting ${skills.length === 1 ? skills[0].name : `${skills.length} skills`}...`);
    setError("");
    try {
      const path = skills.length === 1
        ? await invoke<string>("export_skill_zip", { skillPath: skills[0].path, destination })
        : await invoke<string>("export_skill_collection_zip", {
          skillPaths: skills.map((skill) => skill.path),
          destination,
        });
      setStatusMessage(`Exported ${skills.length === 1 ? `"${skills[0].name}"` : `${skills.length} skills`} to ${path}`);
      if (skills.length > 1) setSelectedSkillIds([]);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  async function editSkillCategory(skill: Skill) {
    const category = window.prompt(
      "Enter a category name. Leave it empty to use the skill's original metadata category.",
      skill.category,
    );
    if (category === null) return;
    setError("");
    try {
      const skills = await invoke<Skill[]>("set_skill_category", {
        skillId: skill.id,
        category,
      });
      setState((current) => current ? { ...current, skills } : current);
      setStatusMessage(category.trim() ? `Category set to "${category.trim()}".` : "Original metadata category restored.");
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function configureAgent(agent: Agent) {
    const result = await open({ directory: true, multiple: false, title: `Choose ${agent.name} skill directory` });
    if (typeof result !== "string") return;
    setBusy(`Verifying ${agent.name}...`);
    setError("");
    try {
      const agents = await invoke<Agent[]>("set_agent_skill_directory", { agentId: agent.id, path: result });
      setState((current) => current ? { ...current, agents } : current);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  async function registerAgent() {
    const name = window.prompt("Enter the coding agent name:");
    if (!name?.trim()) return;
    const path = await open({ directory: true, multiple: false, title: "Choose the agent's skill directory" });
    if (typeof path !== "string") return;
    setBusy("Registering agent...");
    setError("");
    try {
      const agents = await invoke<Agent[]>("register_custom_agent", { name, path });
      setState((current) => current ? { ...current, agents } : current);
      setStatusMessage(`Registered ${name.trim()}. Skills synced to this directory will be managed by UASM.`);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  function openSync(skill: Skill) {
    setSelectedSkill(skill);
    setSelectedAgents(state?.agents.filter((agent) => agent.detected).map((agent) => agent.id) ?? []);
  }

  async function runSync() {
    if (!selectedSkill) return;
    setBusy("Synchronizing skill...");
    setError("");
    try {
      const agents = await invoke<Agent[]>("sync_skill", {
        skillPath: selectedSkill.path,
        agentIds: selectedAgents,
        mode: syncMode,
      });
      setState((current) => current ? { ...current, agents } : current);
      setCapabilities(await invoke<CapabilityEntry[]>("get_capability_matrix"));
      setStatusMessage(`Synchronized "${selectedSkill.name}".`);
      setSelectedSkill(null);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  async function uninstallSkill(skill: Skill, agent: Agent) {
    if (!window.confirm(`Remove "${skill.name}" from ${agent.name}? UASM will only remove an unchanged integration it manages.`)) return;
    setError("");
    try {
      await invoke<Agent[]>("uninstall_skill", { skillId: skill.id, agentId: agent.id });
      await refresh();
      setStatusMessage(`Removed "${skill.name}" from ${agent.name}.`);
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function removeSkill(skill: Skill) {
    if (!window.confirm(`Remove "${skill.name}" from central storage?`)) return;
    setBusy("Removing skill...");
    setError("");
    try {
      const skills = await invoke<Skill[]>("remove_skill", { skillPath: skill.path });
      setState((current) => current ? { ...current, skills } : current);
      setSelectedSkillIds((current) => current.filter((skillId) => skillId !== skill.id));
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  function openLauncher(skillId = "") {
    setLauncherSkillId(skillId);
    const preferredAgentId = (skillId && shortcutSettings?.skillAgentTargets[skillId]) || shortcutSettings?.defaultAgentId;
    const detectedAgentId = activeAgent?.agentId ?? "";
    setLauncherAgentId(
      state?.agents.find((agent) => agent.id === preferredAgentId)?.id ??
      state?.agents.find((agent) => agent.id === detectedAgentId)?.id ??
      state?.agents.find((agent) => agent.detected)?.id ??
      ""
    );
    setLauncherQuery("");
    setLauncherOpen(true);
  }

  async function saveLauncherShortcut() {
    if (!launcherShortcutDraft.trim()) return;
    setError("");
    try {
      const settings = await invoke<ShortcutSettings>("set_launcher_shortcut", { accelerator: launcherShortcutDraft });
      setShortcutSettings(settings);
      setLauncherShortcutDraft(settings.launcherAccelerator);
      setStatusMessage("Launcher shortcut updated.");
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function saveDefaultAgent(agentId: string) {
    setDefaultAgentDraft(agentId);
    setError("");
    try {
      const settings = await invoke<ShortcutSettings>("set_default_agent", { agentId });
      setShortcutSettings(settings);
      setStatusMessage("Default target agent updated.");
    } catch (reason) {
      setError(String(reason));
      setDefaultAgentDraft(shortcutSettings?.defaultAgentId ?? "");
    }
  }

  async function saveSkillAgentTarget(skillId: string, agentId: string) {
    setError("");
    try {
      setShortcutSettings(await invoke<ShortcutSettings>("set_skill_agent_target", { skillId, agentId }));
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function saveSkillShortcut(skillId: string) {
    const accelerator = shortcutDrafts[skillId]?.trim();
    if (!accelerator) return;
    setError("");
    try {
      const settings = await invoke<ShortcutSettings>("set_skill_shortcut", { skillId, accelerator });
      setShortcutSettings(settings);
      setShortcutDrafts((current) => ({ ...current, [skillId]: "" }));
      setStatusMessage("Skill shortcut saved.");
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function deleteSkillShortcut(skillId: string) {
    setError("");
    try {
      const settings = await invoke<ShortcutSettings>("remove_skill_shortcut", { skillId });
      setShortcutSettings(settings);
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function copyInvocationPrompt() {
    if (!launcherSkillId || !launcherAgentId) return;
    setError("");
    setBusy("Preparing invocation...");
    try {
      const prompt = await invoke<string>("get_invocation_prompt", {
        skillId: launcherSkillId,
        agentId: launcherAgentId,
      });
      await navigator.clipboard.writeText(prompt);
      const agentName = state?.agents.find((agent) => agent.id === launcherAgentId)?.name ?? "the selected agent";
      setLauncherOpen(false);
      setStatusMessage(`Invocation prompt copied. Paste it into ${agentName}; UASM does not send it automatically.`);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  const categories = useMemo(() => {
    const values = new Set((state?.skills ?? []).map((skill) => skill.category));
    return ["All", ...Array.from(values).sort()];
  }, [state?.skills]);

  const visibleSkills = useMemo(() => {
    const query = search.trim().toLowerCase();
    const skills = (state?.skills ?? []).filter((skill) =>
      (category === "All" || skill.category === category) &&
      (!query || `${skill.name} ${skill.description} ${skill.category} ${skill.author ?? ""} ${skill.compatibility.join(" ")} ${skill.dependencies.join(" ")}`.toLowerCase().includes(query))
    );
    const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });
    return skills.sort((left, right) => {
      const leftValue = skillSort === "category" ? left.category : skillSort === "version" ? left.version ?? "" : left.name;
      const rightValue = skillSort === "category" ? right.category : skillSort === "version" ? right.version ?? "" : right.name;
      return collator.compare(leftValue, rightValue) || collator.compare(left.name, right.name);
    });
  }, [state?.skills, search, category, skillSort]);

  function toggleVisibleSkillSelection() {
    const visibleIds = visibleSkills.map((skill) => skill.id);
    const allSelected = visibleIds.length > 0 && visibleIds.every((id) => selectedSkillIds.includes(id));
    setSelectedSkillIds((current) => allSelected
      ? current.filter((id) => !visibleIds.includes(id))
      : Array.from(new Set([...current, ...visibleIds])));
  }

  if (!state) {
    return <div className="loading"><span className="spinner" />{error || "Loading UASM..."}</div>;
  }

  if (!state.initialized) {
    return (
      <main className="setup">
        <section className="setup-card">
          <div className="brand-mark">U</div>
          <p className="eyebrow">UNIVERSAL AGENT SKILL MANAGER</p>
          <h1>Choose your central skill library</h1>
          <p className="setup-copy">
            UASM keeps one copy of every skill on your device and gives compatible coding agents controlled access.
          </p>
          <button className="primary wide" onClick={chooseStorage} disabled={Boolean(busy)}>
            {busy || "Choose storage directory"}
          </button>
          {error && <div className="alert">{error}</div>}
        </section>
      </main>
    );
  }

  return (
    <main className="app-shell">
      <aside className="sidebar">
        <div className="brand"><div className="brand-mark small">U</div><span>UASM</span></div>
        <nav>
          <button className={view === "dashboard" ? "nav-item active" : "nav-item"} onClick={() => setView("dashboard")}>
            <span>▦</span> Dashboard
          </button>
          <button className={view === "skills" ? "nav-item active" : "nav-item"} onClick={() => setView("skills")}>
            <span>◇</span> Skills <b>{state.skills.length}</b>
          </button>
          <button className={view === "agents" ? "nav-item active" : "nav-item"} onClick={() => setView("agents")}>
            <span>⌘</span> Agents <b>{state.agents.filter((agent) => agent.detected).length}</b>
          </button>
          <button className={view === "shortcuts" ? "nav-item active" : "nav-item"} onClick={() => setView("shortcuts")}>
            <span>⌨</span> Shortcuts
          </button>
          <button className={view === "sources" ? "nav-item active" : "nav-item"} onClick={() => setView("sources")}>
            <span>◎</span> Sources
          </button>
          <button className={view === "security" ? "nav-item active" : "nav-item"} onClick={() => setView("security")}>
            <span>◈</span> Security
          </button>
          <button className={view === "mcp" ? "nav-item active" : "nav-item"} onClick={() => setView("mcp")}>
            <span>⛓</span> MCP Servers
          </button>
          <button className={view === "capabilities" ? "nav-item active" : "nav-item"} onClick={() => setView("capabilities")}>
            <span>▤</span> Capabilities
          </button>
          <button className={view === "settings" ? "nav-item active" : "nav-item"} onClick={() => setView("settings")}>
            <span>⚙</span> Settings
          </button>
        </nav>
        <div className="storage">
          <span>Central storage</span>
          <button onClick={chooseStorage} title={state.storagePath ?? ""}>
            {state.storagePath?.split(/[\\/]/).pop() || "Choose folder"}
          </button>
        </div>
      </aside>

      <section className="content">
        <header className="topbar">
          <div>
            <p className="eyebrow">WORKSPACE</p>
            <h1>{view === "dashboard" ? "Dashboard" : view === "skills" ? "Skill Explorer" : view === "agents" ? "Coding Agents" : view === "shortcuts" ? "Shortcuts" : view === "sources" ? "Skill Sources" : view === "security" ? "Security Center" : view === "mcp" ? "MCP Servers" : view === "capabilities" ? "Capability Explorer" : "Settings"}</h1>
          </div>
          <div className="actions">
            {view === "skills" && selectedSkillIds.length > 0 && (
              <button className="secondary" onClick={() => exportSkills((state?.skills ?? []).filter((skill) => selectedSkillIds.includes(skill.id)))} disabled={Boolean(busy)}>
                Export selected ({selectedSkillIds.length})
              </button>
            )}
            <button className="secondary" onClick={importZipFile} disabled={Boolean(busy)}>Import ZIP file</button>
            <button className="secondary" onClick={importZipUrl} disabled={Boolean(busy)}>Import ZIP URL</button>
            <button className="primary" onClick={importSkill} disabled={Boolean(busy)}>+ Import skill</button>
          </div>
        </header>

        {busy && <div className="progress">{busy}</div>}
        {statusMessage && <div className="notice" role="status">{statusMessage}<button onClick={() => setStatusMessage("")}>×</button></div>}
        {error && <div className="alert inline">{error}<button onClick={() => setError("")}>×</button></div>}

        {view === "dashboard" && (
          <>
            <div className="metrics">
              <article><span>Central skills</span><strong>{state.skills.length}</strong></article>
              <article><span>Detected agents</span><strong>{state.agents.filter((agent) => agent.detected).length}</strong></article>
              <article><span>Managed directories</span><strong>{state.agents.filter((agent) => agent.manualPath).length}</strong></article>
            </div>
            <div className="storage-summary">Storage used <strong>{formatBytes(state.storageSizeBytes)}</strong></div>
            <div className="dashboard-grid">
              <section className="panel">
                <div className="panel-heading"><h2>Recent skills</h2><button onClick={() => setView("skills")}>View all</button></div>
                {state.skills.length === 0 ? (
                  <div className="empty"><strong>No skills yet</strong><p>Import an existing skill or download a ZIP archive.</p></div>
                ) : (
                  <div className="skill-list compact">
                    {state.skills.slice(0, 5).map((skill) => (
                      <button className="skill-row" key={skill.id} onClick={() => openLauncher(skill.id)}>
                        <span className="skill-icon">{skill.name.charAt(0).toUpperCase()}</span>
                        <span><strong>{skill.name}</strong><small>{skill.category}</small></span>
                        <span className="chevron">›</span>
                      </button>
                    ))}
                  </div>
                )}

              </section>
              <section className="panel">
                <div className="panel-heading"><h2>Agent status</h2><button onClick={() => setView("agents")}>Configure</button></div>
                <div className="agent-list">
                  {state.agents.map((agent) => (
                    <div className="agent-row" key={agent.id}>
                      <span className={agent.detected ? "status-dot on" : "status-dot"} />
                      <span><strong>{agent.name}</strong><small>{agent.detected ? `${agent.skillCount} skills found` : "Not detected"}</small></span>
                    </div>
                  ))}
                </div>
              </section>
            </div>
          </>
        )}

        {view === "skills" && (
          <>
            <div className="toolbar">
              <input value={search} onChange={(event) => setSearch(event.target.value)} placeholder="Search skills..." />
              <select value={category} onChange={(event) => setCategory(event.target.value)}>
                {categories.map((value) => <option key={value}>{value}</option>)}
              </select>
              <select aria-label="Sort skills" value={skillSort} onChange={(event) => setSkillSort(event.target.value as typeof skillSort)}>
                <option value="name">Sort: name</option>
                <option value="category">Sort: category</option>
                <option value="version">Sort: version</option>
              </select>
              <div className="layout-toggle" aria-label="Skill layout">
                <button className={skillLayout === "grid" ? "active" : ""} aria-pressed={skillLayout === "grid"} onClick={() => setSkillLayout("grid")}>Grid</button>
                <button className={skillLayout === "list" ? "active" : ""} aria-pressed={skillLayout === "list"} onClick={() => setSkillLayout("list")}>List</button>
              </div>
              <button className="secondary" onClick={toggleVisibleSkillSelection}>
                {visibleSkills.length > 0 && visibleSkills.every((skill) => selectedSkillIds.includes(skill.id)) ? "Clear visible selection" : "Select visible"}
              </button>
            </div>
            {visibleSkills.length === 0 ? (
              <div className="empty large"><strong>No skills match this view</strong><p>Import a folder containing SKILL.md or download a ZIP archive.</p></div>
            ) : (
              <div className={skillLayout === "grid" ? "skill-grid" : "skill-grid list-layout"}>
                {visibleSkills.map((skill) => (
                  <article className="skill-card" key={skill.id}>
                    <div className="card-top">
                      <span className="skill-icon">{skill.name.charAt(0).toUpperCase()}</span>
                      <span className="card-meta"><span className="tag">{skill.category}</span><label className="skill-select"><input type="checkbox" checked={selectedSkillIds.includes(skill.id)} onChange={() => setSelectedSkillIds((current) => current.includes(skill.id) ? current.filter((id) => id !== skill.id) : [...current, skill.id])} aria-label={`Select ${skill.name} for export`} />Select</label></span>
                    </div>
                    <h3>{skill.name}</h3>
                    <p>{skill.description}</p>
                    <div className="card-actions">
                      <button className="secondary" onClick={() => inspectSkill(skill)}>Inspect</button>
                      <button className="secondary" onClick={() => openSync(skill)}>Sync</button>
                      <button className="primary" onClick={() => openLauncher(skill.id)}>Invoke</button>
                    </div>
                    <button className="text-button metadata-button" onClick={() => setMetadataSkill(skill)}>View metadata</button>
                    <button className="text-button export-skill" onClick={() => exportSkills([skill])}>Export ZIP</button>
                    <button className="text-button category-edit" onClick={() => editSkillCategory(skill)}>Edit category</button>
                    <button className="text-button remove-skill" onClick={() => removeSkill(skill)}>Remove from library</button>
                  </article>
                ))}
              </div>
            )}
          </>
        )}

        {view === "agents" && (
          <>
            <div className="panel-heading"><h2>Registered coding agents</h2><button className="primary" onClick={registerAgent}>Register agent</button></div>
            <div className="agent-grid">
              {state.agents.map((agent) => (
                <article className="agent-card" key={agent.id}>
                  <div className="agent-card-head">
                    <span className={agent.detected ? "status-dot on" : "status-dot"} />
                    <h3>{agent.name}</h3>
                    <span className={agent.detected ? "tag success" : "tag"}>{agent.detected ? "Detected" : "Not detected"}</span>
                  </div>
                  <dl>
                    <div><dt>Configuration</dt><dd>{agent.custom ? "Manual registration" : agent.configPath ? agent.detected ? "Detected" : "Path not detected" : "Unknown"}</dd></div>
                    <div><dt>Skills found</dt><dd>{agent.skillCount}</dd></div>
                    <div><dt>Integration</dt><dd>{agent.custom ? "Manual skill directory" : agent.supportsNativeSkills ? "Native skill directory" : "Extension storage"}</dd></div>
                  </dl>
                  <div className="path-box" title={agent.skillPath ?? ""}>{agent.manualPath ? "Manual: " : ""}{agent.skillPath || "Not configured"}</div>
                  <button className="secondary wide" onClick={() => configureAgent(agent)}>Configure skill directory</button>
                </article>
              ))}
            </div>
          </>
        )}

        {view === "shortcuts" && (
          <section className="panel shortcut-panel">
            <div className="panel-heading"><h2>Global skill launcher</h2></div>
            <div className="launcher-config">
              <p>Open the searchable skill launcher from anywhere with this keyboard shortcut. Choose a default agent, then override it for individual skills when needed.</p>
              {shortcutSettings && !shortcutSettings.launcherRegistered && <div className="alert inline">The global shortcut is not registered (it may conflict with another app). Use “Open launcher” here or choose another shortcut.</div>}
              <div className="shortcut-edit">
                <input
                  aria-label="Global launcher keyboard shortcut"
                  value={launcherShortcutDraft}
                  onChange={(event) => setLauncherShortcutDraft(event.target.value)}
                  placeholder="Ctrl+Shift+Space"
                />
                <button className="primary" onClick={saveLauncherShortcut}>Save shortcut</button>
                <button className="secondary" onClick={() => openLauncher()}>Open launcher</button>
              </div>
              <label className="default-agent-select">
                Default target agent
                <select value={defaultAgentDraft} onChange={(event) => saveDefaultAgent(event.target.value)}>
                  {state.agents.map((agent) => <option key={agent.id} value={agent.id}>{agent.name}{agent.detected ? "" : " (not detected)"}</option>)}
                </select>
              </label>
            </div>
            <div className="panel-heading"><h2>Skill shortcuts and targets</h2></div>
            {state.skills.length === 0 ? (
              <div className="empty"><strong>No skills available</strong><p>Import a skill to assign it a shortcut.</p></div>
            ) : (
              <div className="shortcut-list">
                {state.skills.map((skill) => {
                  const binding = shortcutSettings?.skillShortcuts.find((item) => item.skillId === skill.id);
                  return (
                    <div className="shortcut-row" key={skill.id}>
                      <span className="skill-icon">{skill.name.charAt(0).toUpperCase()}</span>
                      <span className="shortcut-skill"><strong>{skill.name}</strong><small>{skill.category}</small></span>
                      <select
                        aria-label={`Target agent for ${skill.name}`}
                        value={shortcutSettings?.skillAgentTargets[skill.id] ?? ""}
                        onChange={(event) => saveSkillAgentTarget(skill.id, event.target.value)}
                      >
                        <option value="">Default target</option>
                        {state.agents.map((agent) => <option key={agent.id} value={agent.id}>{agent.name}</option>)}
                      </select>
                      {binding && <kbd>{binding.accelerator}</kbd>}
                      {binding && !binding.registered && <span className="tag risk-medium">Not registered</span>}
                      <input
                        aria-label={`Shortcut for ${skill.name}`}
                        value={shortcutDrafts[skill.id] ?? ""}
                        onChange={(event) => setShortcutDrafts((current) => ({ ...current, [skill.id]: event.target.value }))}
                        onKeyDown={(event) => { if (event.key === "Enter") saveSkillShortcut(skill.id); }}
                        placeholder="Ctrl+Alt+K"
                      />
                      <button className="secondary" onClick={() => saveSkillShortcut(skill.id)}>{binding ? "Update" : "Assign"}</button>
                      {binding && <button className="text-button" onClick={() => deleteSkillShortcut(skill.id)}>Remove</button>}
                    </div>
                  );
                })}
              </div>
            )}
          </section>
        )}

        {view === "capabilities" && (
          <section className="panel capability-panel">
            <div className="panel-heading"><h2>Skill availability by agent</h2></div>
            <p className="security-intro">Enabled means UASM manages a working integration; Installed means a skill folder exists but is not managed by UASM; Available means it exists only in central storage; Broken means a managed destination is missing. Runtime access is not verified.</p>
            {state.skills.length === 0 ? <div className="empty"><strong>No central skills</strong><p>Import skills to compare agent availability.</p></div> : (
              <div className="table-scroll">
                <table className="capability-table">
                  <thead><tr><th>Skill</th>{state.agents.map((agent) => <th key={agent.id}>{agent.name}</th>)}</tr></thead>
                  <tbody>{state.skills.map((skill) => (
                    <tr key={skill.id}>
                      <td><strong>{skill.name}</strong><small>{skill.category}</small></td>
                      {state.agents.map((agent) => {
                        const entry = capabilities.find((item) => item.skillId === skill.id && item.agentId === agent.id);
                        return <td key={agent.id}>
                          <span className={`tag capability-${entry?.status ?? "available"}`} title={entry?.detail}>{entry?.status ?? "available"}</span>
                          {entry?.managed && <button className="text-button" onClick={() => uninstallSkill(skill, agent)}>Remove</button>}
                        </td>;
                      })}
                    </tr>
                  ))}</tbody>
                </table>
              </div>
            )}
          </section>
        )}

        {view === "mcp" && (
          <div className="mcp-layout">
            <section className="panel mcp-panel">
              <div className="panel-heading"><h2>Configuration files</h2><button onClick={registerMcpConfig}>+ Register config</button></div>
              <p className="security-intro">UASM detects known JSON and TOML MCP configurations. Edits create a local backup. UASM does not start servers, test connections, or display stored environment-variable values.</p>
              {mcpConfigurations.length === 0 ? <div className="empty"><strong>No MCP configurations found</strong><p>Register an existing JSON or TOML configuration file to manage it.</p></div> : (
                <div className="mcp-configs">
                  {mcpConfigurations.map((config) => (
                    <button className={selectedMcpPath === config.path ? "mcp-config selected" : "mcp-config"} key={config.path} onClick={() => { setSelectedMcpPath(config.path); setEditingMcpName(""); }}>
                      <span><strong>{config.label}</strong><small>{config.servers.length} configured server(s)</small></span>
                      {config.error && <span className="tag risk-medium">Read error</span>}
                      {config.custom && <span className="tag">Custom</span>}
                    </button>
                  ))}
                </div>
              )}
            </section>
            {selectedMcpPath && (
              <section className="panel mcp-panel">
                <div className="panel-heading"><h2>Servers</h2></div>
                <div className="mcp-path">{selectedMcpPath}</div>
                {mcpConfigurations.find((config) => config.path === selectedMcpPath)?.error && <div className="alert inline">{mcpConfigurations.find((config) => config.path === selectedMcpPath)?.error}</div>}
                <div className="mcp-server-list">
                  {(mcpConfigurations.find((config) => config.path === selectedMcpPath)?.servers ?? []).map((name) => (
                    (() => {
                      const detail = mcpConfigurations.find((config) => config.path === selectedMcpPath)?.serverDetails.find((server) => server.name === name);
                      return (
                        <div className="mcp-server-row" key={name}>
                          <span>
                            <strong>{name}</strong>
                            <small>{detail?.status ?? "Configured · connection not verified"}</small>
                            {detail?.duplicate && <small className="mcp-warning">Duplicate server name found in registered configurations</small>}
                            {detail?.compatibleAgents.length ? <small>Compatible: {detail.compatibleAgents.join(", ")}</small> : <small>Compatible agents: not inferred</small>}
                            <small>Permissions: {detail?.permissions.join("; ") ?? "No explicit permission policy"}</small>
                            <small>Tools: {detail?.tools.length ? detail.tools.join(", ") : "Not inspected"}</small>
                            <small>Credential: {detail?.credentialStored ? "Stored securely" : "Not stored"}</small>
                          </span>
                          <input
                            className="mcp-secret"
                            type="password"
                            value={mcpSecret}
                            onChange={(event) => setMcpSecret(event.target.value)}
                            placeholder="OS credential"
                            aria-label={`Credential for ${name}`}
                          />
                          <button className="secondary" onClick={() => storeMcpCredential(name)} disabled={!mcpSecret}>Store</button>
                          {detail?.credentialStored && <button className="text-button" onClick={() => removeMcpCredential(name)}>Remove credential</button>}
                          <button className="secondary" onClick={() => { setEditingMcpName(name); setMcpCommand(""); setMcpArgs(""); }}>Edit</button>
                          <button className="text-button" onClick={() => removeMcpServer(name)}>Remove</button>
                        </div>
                      );
                    })()
                  ))}
                </div>
                <div className="mcp-form">
                  <h3>{editingMcpName ? `Edit ${editingMcpName}` : "Add a server"}</h3>
                  {!editingMcpName && <input value={mcpName} onChange={(event) => setMcpName(event.target.value)} placeholder="Server name" />}
                  <input value={mcpCommand} onChange={(event) => setMcpCommand(event.target.value)} placeholder="Executable command (e.g. npx)" />
                  <textarea value={mcpArgs} onChange={(event) => setMcpArgs(event.target.value)} placeholder="Arguments, one per line" rows={3} />
                  <p>Credentials and environment variables are not entered here. Existing environment settings are preserved when editing a server.</p>
                  <div className="mcp-form-actions">
                    <button className="primary" onClick={editingMcpName ? updateMcpServer : addMcpServer} disabled={!mcpCommand.trim() || (!editingMcpName && !mcpName.trim())}>{editingMcpName ? "Save changes" : "Add server"}</button>
                    {editingMcpName && <button className="secondary" onClick={() => setEditingMcpName("")}>Cancel edit</button>}
                  </div>
                </div>
                {mcpConfigurations.find((config) => config.path === selectedMcpPath)?.custom && <button className="text-button forget-mcp" onClick={() => forgetMcpConfig(mcpConfigurations.find((config) => config.path === selectedMcpPath)!)}>Forget this config</button>}
              </section>
            )}
          </div>
        )}

        {view === "sources" && (
          <div className="sources-layout">
            <section className="panel source-panel">
              <div className="panel-heading"><h2>Built-in skill sources</h2></div>
              <div className="source-list">
                {sources.filter((source) => source.builtIn).map((source) => (
                  <article className="source-row" key={source.id}>
                    <span className="source-icon">↗</span>
                    <span className="source-info"><strong>{source.name}</strong><small>{source.description}</small><button className="source-link" onClick={() => previewSource(source)}>{source.url}</button></span>
                    <button className="secondary" onClick={() => previewSource(source)}>{source.url.includes("github.com") ? "Preview skills" : "Open directory"}</button>
                  </article>
                ))}
              </div>
            </section>
            <section className="panel source-panel">
              <div className="panel-heading"><h2>Your sources</h2></div>
              <div className="source-form">
                <div className="github-token-settings">
                  <strong>Private GitHub repositories</strong>
                  <small>{githubAuthStatus.tokenStored ? "A token is stored securely on this device." : "Optional: add a token to preview private repositories."}</small>
                  <div className="source-form-actions">
                    <input type="password" autoComplete="new-password" value={githubTokenDraft} onChange={(event) => setGithubTokenDraft(event.target.value)} placeholder="GitHub personal access token" aria-label="GitHub personal access token" />
                    <button className="secondary" onClick={saveGitHubToken} disabled={!githubTokenDraft || Boolean(busy)}>Save token</button>
                    {githubAuthStatus.tokenStored && <button className="text-button" onClick={removeGitHubToken} disabled={Boolean(busy)}>Remove</button>}
                  </div>
                </div>
                <input value={sourceName} onChange={(event) => setSourceName(event.target.value)} placeholder="Source name" />
                <input value={sourceUrl} onChange={(event) => setSourceUrl(event.target.value)} placeholder="Repository or source URL" />
                <input value={sourceDescription} onChange={(event) => setSourceDescription(event.target.value)} placeholder="Description (optional)" />
                <div className="source-form-actions">
                  <input value={sourceCategory} onChange={(event) => setSourceCategory(event.target.value)} placeholder="Category" />
                  <button className="secondary" onClick={addSource} disabled={!sourceName || !sourceUrl}>Add source</button>
                  <button className="primary" onClick={previewCustomRepository} disabled={!sourceUrl.includes("github.com")}>Preview GitHub skills</button>
                </div>
              </div>
              <div className="source-list custom-source-list">
                {sources.filter((source) => !source.builtIn).map((source) => (
                  <article className="source-row" key={source.id}>
                    <span className="source-icon">↗</span>
                    <span className="source-info"><strong>{source.name}</strong><small>{source.description || source.category}</small><button className="source-link" onClick={() => previewSource(source)}>{source.url}</button></span>
                    <button className="secondary" onClick={() => previewSource(source)}>{source.url.includes("github.com") ? "Preview" : "Open"}</button>
                    <button className="text-button" onClick={() => removeSource(source)}>Remove</button>
                  </article>
                ))}
              </div>
            </section>
          </div>
        )}

        {view === "security" && (
          <section className="panel security-panel">
            <div className="panel-heading"><h2>Static skill inspection</h2></div>
            <p className="security-intro">Checks for suspicious instructions, credential patterns, shell commands, network references, and executable files. UASM does not execute skill files.</p>
            {state.skills.length === 0 ? (
              <div className="empty"><strong>No skills to inspect</strong><p>Import a skill to get started.</p></div>
            ) : (
              <div className="security-list">
                {state.skills.map((skill) => {
                  const report = securityReports.find((item) => item.skillId === skill.id);
                  return (
                    <div className="security-row" key={skill.id}>
                      <span className="security-skill"><strong>{skill.name}</strong><small>{report ? `${report.findings.length} finding(s)` : "Not inspected"}</small></span>
                      {report && <span className={`tag risk-${report.riskLevel}`}>{report.riskLevel} risk</span>}
                      <button className="secondary" onClick={() => inspectSkill(skill)}>{report ? "Rescan" : "Inspect"}</button>
                      {report && <button className="text-button" onClick={() => setActiveSecurityReport(report)}>Details</button>}
                    </div>
                  );
                })}
              </div>
            )}
          </section>
        )}

        {view === "settings" && (
          <div className="settings-grid">
            <section className="panel settings-card">
              <div className="panel-heading"><h2>Central storage</h2></div>
              <div className="settings-body">
                <p>UASM stores the managed skill library and local backups in this location.</p>
                <div className="settings-path">{state.storagePath}</div>
                <div className="storage-summary">Storage used <strong>{formatBytes(state.storageSizeBytes)}</strong></div>
                <button className="secondary wide" onClick={chooseStorage}>Move library to another directory</button>
              </div>
            </section>
            <section className="panel settings-card">
              <div className="panel-heading"><h2>Backup and restore</h2></div>
              <div className="settings-body">
                <p>Backups contain copies of managed skill folders. Restore adds skills without overwriting existing folders.</p>
                <button className="primary wide" onClick={createBackup} disabled={Boolean(busy)}>Create skill backup</button>
                <button className="secondary wide" onClick={restoreBackup} disabled={Boolean(busy)}>Restore from backup folder</button>
              </div>
            </section>
          </div>
        )}
      </section>

      {stagedSkills.length > 0 && (
        <div className="overlay" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) setStagedSkills([]); }}>
          <section className="dialog staged-dialog" role="dialog" aria-modal="true">
            <div className="dialog-head"><div><p className="eyebrow">SKILL PREVIEW</p><h2>Review skills before installing</h2></div><button onClick={() => setStagedSkills([])}>×</button></div>
            <p>These files were inspected locally. Review findings before choosing which skills to import.</p>
            <div className="staged-list">
              {stagedSkills.map((item) => (
                <article className="staged-item" key={item.skill.path}>
                  <div className="staged-heading"><strong>{item.skill.name}</strong><span className={`tag risk-${item.securityReport.riskLevel}`}>{item.securityReport.riskLevel} risk</span></div>
                  <p>{item.skill.description}</p>
                  {item.securityReport.findings.length === 0 ? <small>No rule matches found; this is not a guarantee of safety.</small> : (
                    <ul>{item.securityReport.findings.map((finding, index) => <li key={`${finding.file}-${index}`}><strong>{finding.category}:</strong> {finding.description} <small>({finding.file})</small></li>)}</ul>
                  )}
                  <button className="primary" onClick={() => installStagedSkill(item)}>Install reviewed skill</button>
                </article>
              ))}
            </div>
            <p className="launcher-note">{stagedSkills[0]?.securityReport.disclaimer}</p>
          </section>
        </div>
      )}

      {activeSecurityReport && (
        <div className="overlay" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) setActiveSecurityReport(null); }}>
          <section className="dialog security-dialog" role="dialog" aria-modal="true">
            <div className="dialog-head"><div><p className="eyebrow">SECURITY REPORT</p><h2>{activeSecurityReport.skillName}</h2></div><button onClick={() => setActiveSecurityReport(null)}>×</button></div>
            <p><span className={`tag risk-${activeSecurityReport.riskLevel}`}>{activeSecurityReport.riskLevel} risk</span> · {activeSecurityReport.findings.length} finding(s)</p>
            {activeSecurityReport.findings.length === 0 ? <div className="empty report-empty"><strong>No rule matches found</strong><p>This does not guarantee that the skill is safe.</p></div> : (
              <ul className="report-findings">{activeSecurityReport.findings.map((finding, index) => <li key={`${finding.file}-${index}`}><span className={`tag risk-${finding.severity}`}>{finding.severity}</span><strong>{finding.category}</strong><small>{finding.file}</small><p>{finding.description}</p></li>)}</ul>
            )}
            <p className="launcher-note">{activeSecurityReport.disclaimer}</p>
          </section>
        </div>
      )}

      {metadataSkill && (
        <div className="overlay" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) setMetadataSkill(null); }}>
          <section className="dialog metadata-dialog" role="dialog" aria-modal="true" aria-label={`${metadataSkill.name} metadata`}>
            <div className="dialog-head"><div><p className="eyebrow">SKILL METADATA</p><h2>{metadataSkill.name}</h2></div><button onClick={() => setMetadataSkill(null)} aria-label="Close metadata">×</button></div>
            <p>{metadataSkill.description}</p>
            <dl className="metadata-grid">
              <div><dt>Version</dt><dd>{metadataSkill.version || "Not specified"}</dd></div>
              <div><dt>Author</dt><dd>{metadataSkill.author || "Not specified"}</dd></div>
              <div><dt>Category</dt><dd>{metadataSkill.category}</dd></div>
              <div><dt>Source</dt><dd>{metadataSkill.source}</dd></div>
              <div><dt>Declared compatibility</dt><dd>{metadataSkill.compatibility.length ? metadataSkill.compatibility.join(", ") : "Not specified"}</dd></div>
              <div><dt>Dependencies</dt><dd>{metadataSkill.dependencies.length ? metadataSkill.dependencies.join(", ") : "None specified"}</dd></div>
              <div><dt>Security status</dt><dd>{(() => {
                const report = securityReports.find((item) => item.skillId === metadataSkill.id);
                return report ? `${report.riskLevel} risk · ${report.findings.length} finding(s)` : "Not inspected";
              })()}</dd></div>
              <div className="metadata-path"><dt>Central path</dt><dd>{metadataSkill.path}</dd></div>
            </dl>
          </section>
        </div>
      )}

      {selectedSkill && (
        <div className="overlay" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) setSelectedSkill(null); }}>
          <section className="dialog" role="dialog" aria-modal="true">
            <div className="dialog-head"><div><p className="eyebrow">SYNCHRONIZE</p><h2>{selectedSkill.name}</h2></div><button onClick={() => setSelectedSkill(null)}>×</button></div>
            <p>Select the coding agents that should receive this skill.</p>
            <div className="dialog-agents">
              {state.agents.map((agent) => (
                <label key={agent.id} className={!agent.detected ? "disabled" : ""}>
                  <input
                    type="checkbox"
                    checked={selectedAgents.includes(agent.id)}
                    disabled={!agent.detected}
                    onChange={(event) => setSelectedAgents((current) => event.target.checked ? [...current, agent.id] : current.filter((id) => id !== agent.id))}
                  />
                  <span><strong>{agent.name}</strong><small>{agent.skillPath || "No directory configured"}</small></span>
                </label>
              ))}
            </div>
            <div className="mode">
              <button className={syncMode === "copy" ? "active" : ""} onClick={() => setSyncMode("copy")}><strong>Managed copy</strong><small>Independent, safe copy</small></button>
              <button className={syncMode === "link" ? "active" : ""} onClick={() => setSyncMode("link")}><strong>Directory symbolic link</strong><small>May require Windows Developer Mode</small></button>
            </div>
            <div className="dialog-actions"><button className="secondary" onClick={() => setSelectedSkill(null)}>Cancel</button><button className="primary" onClick={runSync} disabled={busy !== "" || selectedAgents.length === 0}>Sync skill</button></div>
          </section>
        </div>
      )}

      {launcherOpen && (
        <div className="overlay launcher-overlay" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) setLauncherOpen(false); }}>
          <section className="dialog launcher-dialog" role="dialog" aria-modal="true" aria-label="UASM skill launcher">
            <div className="dialog-head">
              <div><p className="eyebrow">UASM SKILL LAUNCHER</p><h2>Choose a skill</h2></div>
              <button onClick={() => setLauncherOpen(false)} aria-label="Close launcher">×</button>
            </div>
            <input
              autoFocus
              className="launcher-search"
              value={launcherQuery}
              onChange={(event) => setLauncherQuery(event.target.value)}
              placeholder="Search skills..."
            />
            <div className="launcher-results">
              {state.skills
                .filter((skill) => `${skill.name} ${skill.description} ${skill.category}`.toLowerCase().includes(launcherQuery.toLowerCase()))
                .map((skill) => (
                  <button
                    className={launcherSkillId === skill.id ? "launcher-skill selected" : "launcher-skill"}
                    key={skill.id}
                    onClick={() => setLauncherSkillId(skill.id)}
                  >
                    <span className="skill-icon">{skill.name.charAt(0).toUpperCase()}</span>
                    <span><strong>{skill.name}</strong><small>{skill.description}</small></span>
                  </button>
                ))}
              {state.skills.length === 0 && <div className="empty"><strong>No skills available</strong><p>Import a skill first.</p></div>}
            </div>
            <div className="launcher-footer">
              {activeAgent && (
                <span className="active-agent-note" title={activeAgent.project ?? undefined}>
                  Active: {activeAgent.application}
                  {activeAgent.agentName ? ` · Detected ${activeAgent.agentName}` : " · Agent not identified"}
                </span>
              )}
              <label htmlFor="launcher-agent">Target agent</label>
              <select id="launcher-agent" value={launcherAgentId} onChange={(event) => setLauncherAgentId(event.target.value)}>
                <option value="">Select an agent...</option>
                {state.agents.filter((agent) => agent.detected).map((agent) => <option key={agent.id} value={agent.id}>{agent.name}</option>)}
              </select>
              <button className="primary" onClick={copyInvocationPrompt} disabled={!launcherSkillId || !launcherAgentId || Boolean(busy)}>
                Copy invocation prompt
              </button>
            </div>
            <p className="launcher-note">UASM prepares the prompt and copies it to your clipboard. Review and paste it into the target agent yourself.</p>
          </section>
        </div>
      )}
    </main>
  );
}

export default App;
