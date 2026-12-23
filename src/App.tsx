import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { confirm, open, save } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import "./App.css";
import type { Agent, Skill, AppState, View, ShortcutSettings, SkillSource, GitHubAuthStatus, SecurityReport, StagedSkill, McpConfiguration, CapabilityEntry, ActiveAgent, RestoreResult } from "./types";
import { Icon } from "./components/Icon";
import { agentOptions, isLeftoverConfig, pickDetectedAgent, undetectedReason } from "./utils/agents";
import { exportFileName, formatBytes } from "./utils/format";
import { changedArgs, parseArgs } from "./utils/mcp";

const VIEWS: { id: View; label: string; title: string; subtitle: string }[] = [
  { id: "dashboard", label: "Dashboard", title: "Dashboard", subtitle: "Your skill library and coding agents at a glance" },
  { id: "skills", label: "Skills", title: "Skill Explorer", subtitle: "Search, inspect and share the skills in your library" },
  { id: "agents", label: "Agents", title: "Coding Agents", subtitle: "Agents installed on this computer and where they find skills" },
  { id: "shortcuts", label: "Shortcuts", title: "Shortcuts", subtitle: "Open skills from anywhere with the keyboard" },
  { id: "sources", label: "Sources", title: "Skill Sources", subtitle: "Find new skills and preview them before installing" },
  { id: "security", label: "Security", title: "Security Center", subtitle: "Check skills for risky instructions and commands" },
  { id: "mcp", label: "MCP Servers", title: "MCP Servers", subtitle: "Manage the servers in your MCP configuration files" },
  { id: "capabilities", label: "Capabilities", title: "Capability Explorer", subtitle: "See which agent can use which skill" },
  { id: "settings", label: "Settings", title: "Settings", subtitle: "Library location, backup and restore" },
];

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
  const [chosenMcpPath, setSelectedMcpPath] = useState("");
  const [showLeftoverMcp, setShowLeftoverMcp] = useState(false);
  const [mcpName, setMcpName] = useState("");
  const [mcpCommand, setMcpCommand] = useState("");
  const [mcpArgs, setMcpArgs] = useState("");
  const [savedMcpArgs, setSavedMcpArgs] = useState("");
  const [editingMcpName, setEditingMcpName] = useState("");
  const [mcpSecrets, setMcpSecrets] = useState<Record<string, string>>({});
  const [capabilities, setCapabilities] = useState<CapabilityEntry[]>([]);
  const [activeAgent, setActiveAgent] = useState<ActiveAgent | null>(null);

  const leftoverMcp = mcpConfigurations.filter((config) => isLeftoverConfig(config, state?.agents ?? []));
  const visibleMcp = showLeftoverMcp ? mcpConfigurations : mcpConfigurations.filter((config) => !leftoverMcp.includes(config));
  const selectedMcpPath = visibleMcp.some((config) => config.path === chosenMcpPath) ? chosenMcpPath : visibleMcp[0]?.path ?? "";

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
    if (!await confirm("Restore skills from this backup? Skills that still exist are left unchanged.")) return;
    setBusy("Restoring backup...");
    setError("");
    try {
      const { state: next, restored, skipped } = await invoke<RestoreResult>("restore_storage_backup", { backupPath: selected });
      setState(next);
      setCapabilities(await invoke<CapabilityEntry[]>("get_capability_matrix"));
      setStatusMessage(`Restored ${restored} skill(s)${skipped ? `; left ${skipped} existing skill(s) unchanged` : ""}.`);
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
    const args = parseArgs(mcpArgs);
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

  function mcpSecretKey(serverName: string) {
    return JSON.stringify([selectedMcpPath, serverName]);
  }

  function editMcpServer(name: string, command: string, args: string[]) {
    const text = args.join("\n");
    setEditingMcpName(name);
    setMcpCommand(command);
    setMcpArgs(text);
    setSavedMcpArgs(text);
  }

  function stopEditingMcpServer() {
    setEditingMcpName("");
    setMcpCommand("");
    setMcpArgs("");
  }

  async function updateMcpServer() {
    if (!selectedMcpPath || !editingMcpName || !mcpCommand.trim()) return;
    const args = changedArgs(mcpArgs, savedMcpArgs);
    setError("");
    try {
      const configs = await invoke<McpConfiguration[]>("update_mcp_server", {
        path: selectedMcpPath,
        name: editingMcpName,
        command: mcpCommand.trim(),
        args,
      });
      setMcpConfigurations(configs);
      stopEditingMcpServer();
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function removeMcpServer(name: string) {
    if (!selectedMcpPath || !await confirm(`Remove MCP server "${name}" from this configuration? Its saved credential is deleted too.`)) return;
    setError("");
    try {
      setMcpConfigurations(await invoke<McpConfiguration[]>("remove_mcp_server", { path: selectedMcpPath, name }));
    } catch (reason) {
      setError(String(reason));
      // The server can be gone even when deleting its saved credential failed.
      invoke<McpConfiguration[]>("get_mcp_configurations").then(setMcpConfigurations).catch(() => {});
    }
  }

  async function storeMcpCredential(name: string) {
    const key = mcpSecretKey(name);
    const secret = mcpSecrets[key];
    if (!selectedMcpPath || !secret) return;
    setError("");
    try {
      setMcpConfigurations(await invoke<McpConfiguration[]>("set_mcp_credential", {
        path: selectedMcpPath,
        serverName: name,
        secret,
      }));
      setMcpSecrets((current) => ({ ...current, [key]: "" }));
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
    if (!config.custom || !await confirm(`Stop showing "${config.label}" in UASM? The configuration file will not be deleted.`)) return;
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
    if (!await confirm(`Install "${item.skill.name}" from the inspected repository? Review the findings before continuing.`)) return;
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
      const skillAgentId = shortcuts.skillAgentTargets[event.payload];
      const detected = await invoke<ActiveAgent>("get_active_agent");
      setActiveAgent(detected);
      setLauncherAgentId(pickDetectedAgent(current.agents, [skillAgentId, detected.agentId, shortcuts.defaultAgentId]));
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
    if (state?.initialized && !await confirm("Choose a destination for the central library? UASM will copy managed skills and keep the old files in place.")) return;
    const result = await open({ directory: true, multiple: false, title: "Choose the global skill directory" });
    if (typeof result !== "string") return;
    setBusy("Setting up storage...");
    setError("");
    try {
      const command = state?.initialized ? "move_storage_directory" : "set_storage_directory";
      setState(await invoke<AppState>(command, { path: result }));
      // Skill IDs change with the library path, so reload everything keyed by them.
      setSelectedSkillIds([]);
      await refresh();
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
    const filename = exportFileName(skills.map((skill) => skill.name));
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

  async function setAgentDirectory(agent: Agent, path: string | null) {
    setBusy(`Updating ${agent.name}...`);
    setError("");
    try {
      const agents = await invoke<Agent[]>("set_agent_skill_directory", { agentId: agent.id, path });
      setState((current) => current ? { ...current, agents } : current);
      setCapabilities(await invoke<CapabilityEntry[]>("get_capability_matrix"));
      setStatusMessage(`Skill directory updated for ${agent.name}.`);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  async function configureAgent(agent: Agent) {
    const result = await open({ directory: true, multiple: false, title: `Choose ${agent.name} skill directory` });
    if (typeof result === "string") await setAgentDirectory(agent, result);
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

  async function setAgentPresence(agent: Agent, presence: Agent["presence"]) {
    setError("");
    try {
      await invoke<Agent[]>("set_agent_presence", { agentId: agent.id, presence });
      await refresh();
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function removeAgent(agent: Agent) {
    if (!await confirm(`Remove "${agent.name}" from UASM? Its skill directory and files will not be deleted.`)) return;
    setBusy(`Removing ${agent.name}...`);
    setError("");
    try {
      await invoke<Agent[]>("remove_custom_agent", { agentId: agent.id });
      await refresh();
      setStatusMessage(`Removed ${agent.name}.`);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  function openSync(skill: Skill) {
    setSelectedSkill(skill);
    setSelectedAgents(state?.agents.filter((agent) => agent.detected && !agent.usesGlobalDirectory).map((agent) => agent.id) ?? []);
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
    if (!await confirm(`Remove "${skill.name}" from ${agent.name}? UASM will only remove an unchanged integration it manages.`)) return;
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
    if (!await confirm(`Remove "${skill.name}" from central storage?`)) return;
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
    setLauncherAgentId(pickDetectedAgent(state?.agents ?? [], [
      shortcutSettings?.skillAgentTargets[skillId],
      shortcutSettings?.defaultAgentId,
      activeAgent?.agentId,
    ]));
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

  // The selected category disappears when its last skill is removed or recategorized.
  const activeCategory = categories.includes(category) ? category : "All";

  const visibleSkills = useMemo(() => {
    const query = search.trim().toLowerCase();
    const skills = (state?.skills ?? []).filter((skill) =>
      (activeCategory === "All" || skill.category === activeCategory) &&
      (!query || `${skill.name} ${skill.description} ${skill.category} ${skill.author ?? ""} ${skill.compatibility.join(" ")} ${skill.dependencies.join(" ")}`.toLowerCase().includes(query))
    );
    const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });
    return skills.sort((left, right) => {
      const leftValue = skillSort === "category" ? left.category : skillSort === "version" ? left.version ?? "" : left.name;
      const rightValue = skillSort === "category" ? right.category : skillSort === "version" ? right.version ?? "" : right.name;
      return collator.compare(leftValue, rightValue) || collator.compare(left.name, right.name);
    });
  }, [state?.skills, search, activeCategory, skillSort]);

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
          <h1>Choose your global skill directory</h1>
          <p className="setup-copy">
            UASM keeps one copy of every skill here, and every coding agent is set to use it. You can give any agent its own directory later.
          </p>
          <button className="primary wide" onClick={chooseStorage} disabled={Boolean(busy)}>
            {busy || "Choose global directory"}
          </button>
          {error && <div className="alert">{error}</div>}
        </section>
      </main>
    );
  }

  const detectedAgents = state.agents.filter((agent) => agent.detected);
  const otherAgents = state.agents.filter((agent) => !agent.detected);
  // Keep managed copies removable after their agent has been uninstalled.
  const capabilityAgents = state.agents.filter((agent) =>
    agent.detected || capabilities.some((entry) => entry.agentId === agent.id && entry.managed));
  const currentView = VIEWS.find((item) => item.id === view)!;

  return (
    <main className="app-shell">
      <aside className="sidebar">
        <div className="brand"><div className="brand-mark small">U</div><span>UASM</span></div>
        <nav>
          {VIEWS.map(({ id, label }) => (
            <button key={id} className={view === id ? "nav-item active" : "nav-item"} aria-current={view === id ? "page" : undefined} title={label} onClick={() => setView(id)}>
              <Icon name={id} /><span>{label}</span>
              {id === "skills" && <b>{state.skills.length}</b>}
              {id === "agents" && <b>{detectedAgents.length}</b>}
            </button>
          ))}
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
            <h1>{currentView.title}</h1>
            <p className="subtitle">{currentView.subtitle}</p>
          </div>
          <div className="actions">
            {view === "skills" && selectedSkillIds.length > 0 && (
              <button className="secondary" onClick={() => exportSkills((state?.skills ?? []).filter((skill) => selectedSkillIds.includes(skill.id)))} disabled={Boolean(busy)}>
                Export selected ({selectedSkillIds.length})
              </button>
            )}
            {view === "agents" && <button className="primary" onClick={registerAgent} disabled={Boolean(busy)}>+ Register agent</button>}
            {(view === "dashboard" || view === "skills") && <>
            <button className="secondary" onClick={importZipFile} disabled={Boolean(busy)}>Import ZIP file</button>
            <button className="secondary" onClick={importZipUrl} disabled={Boolean(busy)}>Import ZIP URL</button>
            <button className="primary" onClick={importSkill} disabled={Boolean(busy)}>+ Import skill</button>
            </>}
          </div>
        </header>

        {busy && <div className="progress">{busy}</div>}
        {statusMessage && <div className="notice" role="status">{statusMessage}<button onClick={() => setStatusMessage("")}>×</button></div>}
        {error && <div className="alert inline">{error}<button onClick={() => setError("")}>×</button></div>}

        {view === "dashboard" && (
          <>
            <div className="metrics">
              <article><span>Central skills</span><strong>{state.skills.length}</strong></article>
              <article><span>Installed agents</span><strong>{detectedAgents.length}</strong></article>
              <article><span>Storage used</span><strong>{formatBytes(state.storageSizeBytes)}</strong></article>
            </div>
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
                <div className="panel-heading"><h2>Installed agents</h2><button onClick={() => setView("agents")}>Configure</button></div>
                {detectedAgents.length === 0 && <div className="empty"><strong>No coding agents found</strong><p>Open Agents to add one yourself.</p></div>}
                <div className="agent-list">
                  {detectedAgents.map((agent) => (
                    <div className="agent-row" key={agent.id}>
                      <span className="status-dot on" />
                      <span><strong>{agent.name}</strong><small>{agent.skillCount} {agent.skillCount === 1 ? "skill" : "skills"} · {agent.usesGlobalDirectory ? "global directory" : "own directory"}</small></span>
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
              <select value={activeCategory} onChange={(event) => setCategory(event.target.value)}>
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
                    <div className="card-links">
                      <button className="text-button" onClick={() => setMetadataSkill(skill)}>Details</button>
                      <button className="text-button" onClick={() => exportSkills([skill])}>Export</button>
                      <button className="text-button" onClick={() => editSkillCategory(skill)}>Category</button>
                      <button className="text-button danger" onClick={() => removeSkill(skill)}>Remove</button>
                    </div>
                  </article>
                ))}
              </div>
            )}
          </>
        )}

        {view === "agents" && (
          <>
            {detectedAgents.length === 0 && <div className="empty large"><strong>No coding agents found</strong><p>Install one, or mark an agent below as installed.</p></div>}
            <div className="agent-grid">
              {detectedAgents.map((agent) => (
                <article className="agent-card" key={agent.id}>
                  <div className="agent-card-head">
                    <span className="skill-icon">{agent.name.charAt(0).toUpperCase()}</span>
                    <h3>{agent.name}</h3>
                    <span className="tag success">{agent.custom ? "Registered" : agent.presence === "shown" ? "Added by you" : "Installed"}</span>
                  </div>
                  <dl>
                    {!agent.custom && <div><dt>Found by</dt><dd title={agent.detectedBy ?? ""}>{agent.detectedBy ?? "Marked as installed by you"}</dd></div>}
                    <div><dt>Skills found</dt><dd>{agent.skillCount}</dd></div>
                    <div><dt>Skill directory</dt><dd>{agent.usesGlobalDirectory ? "Global" : agent.manualPath && agent.manualPath !== agent.nativePath ? "Custom" : "Agent's own folder"}</dd></div>
                  </dl>
                  <div className="path-box" title={agent.skillPath ?? ""}>{agent.skillPath || "Not configured"}</div>
                  <button className="secondary wide" onClick={() => configureAgent(agent)} disabled={Boolean(busy)}>Choose custom directory</button>
                  {!agent.usesGlobalDirectory && <button className="text-button directory-option" onClick={() => setAgentDirectory(agent, null)} disabled={Boolean(busy)}>Use global directory</button>}
                  {agent.nativePath && agent.skillPath !== agent.nativePath && <button className="text-button directory-option" title={agent.nativePath} onClick={() => setAgentDirectory(agent, agent.nativePath)} disabled={Boolean(busy)}>Use {agent.name}'s own folder</button>}
                  {agent.custom && <button className="text-button directory-option" onClick={() => removeAgent(agent)} disabled={Boolean(busy)}>Remove agent</button>}
                  {!agent.custom && <button className="text-button directory-option" onClick={() => setAgentPresence(agent, agent.presence === "shown" ? null : "hidden")}>Not installed? Hide</button>}
                </article>
              ))}
            </div>
            {otherAgents.length > 0 && (
              <details className="panel other-agents">
                <summary>Not installed <b>{otherAgents.length}</b></summary>
                <p className="security-intro">UASM looks for each agent's program or editor extension. Leftover settings folders are ignored. If one of these is installed somewhere unusual, mark it as installed.</p>
                {otherAgents.map((agent) => (
                  <div className="other-agent" key={agent.id}>
                    <span><strong>{agent.name}</strong><small>{undetectedReason(agent)}</small></span>
                    {agent.custom
                      ? <button className="text-button" onClick={() => removeAgent(agent)} disabled={Boolean(busy)}>Remove agent</button>
                      : agent.presence === "hidden"
                        ? <button className="secondary" onClick={() => setAgentPresence(agent, null)}>Detect automatically</button>
                        : <button className="secondary" onClick={() => setAgentPresence(agent, "shown")}>Mark as installed</button>}
                  </div>
                ))}
              </details>
            )}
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
                  {agentOptions(state.agents, defaultAgentDraft).map((agent) => <option key={agent.id} value={agent.id}>{agent.name}{agent.detected ? "" : " (not installed)"}</option>)}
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
                        {agentOptions(state.agents, shortcutSettings?.skillAgentTargets[skill.id]).map((agent) => <option key={agent.id} value={agent.id}>{agent.name}{agent.detected ? "" : " (not installed)"}</option>)}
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
            <p className="security-intro">Global means the agent is set to the global skill directory; Enabled means UASM manages a working integration; Installed means a skill folder exists but is not managed by UASM; Available means it exists only in central storage; Broken means a managed destination is missing. Runtime access is not verified.</p>
            {state.skills.length === 0 ? <div className="empty"><strong>No central skills</strong><p>Import skills to compare agent availability.</p></div> : (
              <div className="table-scroll">
                <table className="capability-table">
                  <thead><tr><th>Skill</th>{capabilityAgents.map((agent) => <th key={agent.id}>{agent.name}</th>)}</tr></thead>
                  <tbody>{state.skills.map((skill) => (
                    <tr key={skill.id}>
                      <td><strong>{skill.name}</strong><small>{skill.category}</small></td>
                      {capabilityAgents.map((agent) => {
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
              {visibleMcp.length === 0 ? <div className="empty"><strong>No MCP configurations found</strong><p>Register an existing JSON or TOML configuration file to manage it.</p></div> : (
                <div className="mcp-configs">
                  {visibleMcp.map((config) => (
                    <button className={selectedMcpPath === config.path ? "mcp-config selected" : "mcp-config"} key={config.path} onClick={() => { setSelectedMcpPath(config.path); if (editingMcpName) stopEditingMcpServer(); }}>
                      <span><strong>{config.label}</strong><small>{config.servers.length} configured server(s)</small></span>
                      {config.error && <span className="tag risk-medium">Read error</span>}
                      {config.custom && <span className="tag">Custom</span>}
                    </button>
                  ))}
                </div>
              )}
              {leftoverMcp.length > 0 && (
                <button className="text-button leftover-toggle" onClick={() => { setShowLeftoverMcp(!showLeftoverMcp); stopEditingMcpServer(); }}>
                  {showLeftoverMcp ? "Hide" : "Show"} {leftoverMcp.length} from agents that aren't installed
                </button>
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
                            {detail?.remote && <small>Connects to a URL; change it in the configuration file</small>}
                            {detail?.duplicate && <small className="mcp-warning">Duplicate server name found in registered configurations</small>}
                            {detail?.compatibleAgents.length ? <small>Compatible: {detail.compatibleAgents.join(", ")}</small> : <small>Compatible agents: not inferred</small>}
                            <small>Permissions: {detail?.permissions.join("; ") ?? "No explicit permission policy"}</small>
                            <small>Tools: {detail?.tools.length ? detail.tools.join(", ") : "Not inspected"}</small>
                            <small>Credential: {detail?.credentialStored ? "Stored securely" : "Not stored"}</small>
                          </span>
                          <input
                            className="mcp-secret"
                            type="password"
                            value={mcpSecrets[mcpSecretKey(name)] ?? ""}
                            onChange={(event) => setMcpSecrets((current) => ({ ...current, [mcpSecretKey(name)]: event.target.value }))}
                            placeholder="OS credential"
                            aria-label={`Credential for ${name}`}
                          />
                          <button className="secondary" onClick={() => storeMcpCredential(name)} disabled={!mcpSecrets[mcpSecretKey(name)]}>Store</button>
                          {detail?.credentialStored && <button className="text-button" onClick={() => removeMcpCredential(name)}>Remove credential</button>}
                          {!detail?.remote && <button className="secondary" onClick={() => editMcpServer(name, detail?.command ?? "", detail?.args ?? [])}>Edit</button>}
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
                    {editingMcpName && <button className="secondary" onClick={stopEditingMcpServer}>Cancel edit</button>}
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
                <p>Backups contain copies of managed skill folders. Restore adds missing skills and leaves existing folders unchanged.</p>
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
            <p>Select the coding agents that should receive this skill. Agents set to the global directory don't need a copy.</p>
            <div className="dialog-agents">
              {detectedAgents.map((agent) => (
                <label key={agent.id} className={agent.usesGlobalDirectory ? "disabled" : ""}>
                  <input
                    type="checkbox"
                    checked={selectedAgents.includes(agent.id)}
                    disabled={agent.usesGlobalDirectory}
                    onChange={(event) => setSelectedAgents((current) => event.target.checked ? [...current, agent.id] : current.filter((id) => id !== agent.id))}
                  />
                  <span><strong>{agent.name}</strong><small>{agent.usesGlobalDirectory ? "Uses the global directory" : agent.skillPath || "No directory configured"}</small></span>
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
                  {detectedAgents.some((agent) => agent.id === activeAgent.agentId) ? ` · Detected ${activeAgent.agentName}` : " · Agent not identified"}
                </span>
              )}
              <label htmlFor="launcher-agent">Target agent</label>
              <select id="launcher-agent" value={launcherAgentId} onChange={(event) => setLauncherAgentId(event.target.value)}>
                <option value="">Select an agent...</option>
                {detectedAgents.map((agent) => <option key={agent.id} value={agent.id}>{agent.name}</option>)}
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
