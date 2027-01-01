import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { confirm, open, save } from "@tauri-apps/plugin-dialog";
import { openUrl, revealItemInDir } from "@tauri-apps/plugin-opener";
import type { ShortcutSettings, View, Agent, Skill, AppState, DownloadProgress, SkillSource, GitHubAuthStatus, SecurityReport, StagedSkill, McpConfiguration, CapabilityEntry, ActiveAgent, RestoreResult, GlobalSwitchPlan, GlobalSwitchResult, GlobalSyncReport, BatchInstall } from "../types";
import { pickDetectedAgent } from "../utils/agents";
import { exportFileName, formatBytes } from "../utils/format";
import { useLibraryTools } from "./useLibraryTools";
import { useMcp } from "./useMcp";
import { usePrompt } from "./usePrompt";
import { useSecurity } from "./useSecurity";
import { useShortcuts } from "./useShortcuts";

/** The state of the whole window and everything the user can do in it. */
export function useUasm() {
  const [state, setState] = useState<AppState | null>(null);
  const [view, setView] = useState<View>("dashboard");
  const [search, setSearch] = useState("");
  const [category, setCategory] = useState("All");
  const [skillSort, setSkillSort] = useState<"name" | "category" | "tag" | "version">("name");
  const [skillGrouping, setSkillGrouping] = useState<"none" | "tag" | "group">("none");
  const [skillLayout, setSkillLayout] = useState<"grid" | "list">("grid");
  const [busy, setBusy] = useState("");
  const [progress, setProgress] = useState<DownloadProgress | null>(null);
  const [error, setError] = useState("");
  /** The skills in the synchronize dialog. */
  const [syncSkills, setSyncSkills] = useState<Skill[]>([]);
  const [tagSkill, setTagSkill] = useState<Skill | null>(null);
  const [selectedSkillIds, setSelectedSkillIds] = useState<string[]>([]);
  const [selectedAgents, setSelectedAgents] = useState<string[]>([]);
  const [syncMode, setSyncMode] = useState<"copy" | "link">("copy");
  const [statusMessage, setStatusMessage] = useState("");
  const [sources, setSources] = useState<SkillSource[]>([]);
  const [sourceName, setSourceName] = useState("");
  const [sourceUrl, setSourceUrl] = useState("");
  const [sourceDescription, setSourceDescription] = useState("");
  const [sourceCategory, setSourceCategory] = useState("Community");
  const [githubTokenDraft, setGithubTokenDraft] = useState("");
  const [githubAuthStatus, setGithubAuthStatus] = useState<GitHubAuthStatus>({ tokenStored: false });
  const [metadataSkill, setMetadataSkill] = useState<Skill | null>(null);
  const [stagedSkills, setStagedSkills] = useState<StagedSkill[]>([]);
  const [capabilities, setCapabilities] = useState<CapabilityEntry[]>([]);
  const [activeAgent, setActiveAgent] = useState<ActiveAgent | null>(null);
  /** Null while unknown, and in builds that cannot start by themselves. */
  const [startAtLogin, setStartAtLoginState] = useState<boolean | null>(null);
  const [setupStartAtLogin, setSetupStartAtLogin] = useState(true);
  const [setupAutoConnect, setSetupAutoConnect] = useState(true);
  const [globalSwitch, setGlobalSwitch] = useState<GlobalSwitchPlan | null>(null);
  const [globalSwitchOptions, setGlobalSwitchOptions] = useState({ importSkills: true, shareAll: true, keepBackup: true });
  const agents = state?.agents ?? [];
  const detectedAgents = agents.filter((agent) => agent.detected);
  const otherAgents = agents.filter((agent) => !agent.detected);
  // Keep managed copies removable after their agent has been uninstalled.
  const capabilityAgents = agents.filter((agent) =>
    agent.detected || capabilities.some((entry) => entry.agentId === agent.id && entry.managed));
  // Most agents only look in their own folder, so these need a manual prompt for every skill.
  const agentsOnGlobalDirectory = detectedAgents.filter((agent) => agent.usesGlobalDirectory && agent.nativePath && !agent.connected);
  const connectedAgents = detectedAgents.filter((agent) => agent.connected);
  const unconnectedAgents = detectedAgents.filter((agent) => !agent.connected);

  /** Skills that at least one agent has. */
  const activeSkillIds = useMemo(() => new Set(capabilities.filter((entry) => entry.status === "enabled" || entry.status === "installed").map((entry) => entry.skillId)), [capabilities]);

  const { ask, prompt } = usePrompt();
  const mcp = useMcp(agents, setError);
  const shortcuts = useShortcuts({ setView, state, activeAgent, setBusy, setError, setStatusMessage });
  const security = useSecurity({ state, view, connectedAgents, capabilities, setBusy, setError, setStatusMessage, setCapabilities });
  const { setSecurityReports } = security;
  const libraryTools = useLibraryTools({
    state, view, setBusy, setError, setStatusMessage, setCapabilities, setSecurityReports, setStagedSkills,
    setSkills: (skills) => setState((current) => current ? { ...current, skills } : current),
  });
  const { setMcpConfigurations } = mcp;
  const { setShortcutSettings, setDefaultAgentDraft, setLauncherOpen, setLauncherSkillId, setLauncherAgentId, setLauncherQuery, setLauncherShortcutDraft } = shortcuts;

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
    try {
      setStartAtLoginState(await invoke<boolean | null>("get_start_at_login"));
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

  /** `group` is the skill group to install into, or empty. */
  async function installStagedSkill(item: StagedSkill, group = "") {
    if (!await confirm(`Install "${item.skill.name}" from the inspected repository? Review the findings before continuing.`)) return;
    setBusy(`Installing ${item.skill.name}...`);
    setError("");
    try {
      const skills = await invoke<Skill[]>("install_staged_skill", { stagedPath: item.skill.path, group: group.trim() || undefined });
      setState((current) => current ? { ...current, skills } : current);
      setStagedSkills((current) => current.filter((entry) => entry.skill.path !== item.skill.path));
      setSecurityReports(await invoke<SecurityReport[]>("get_security_reports"));
      setCapabilities(await invoke<CapabilityEntry[]>("get_capability_matrix"));
      setView("skills");
      // A skill in the library reaches an agent only after it is synchronized.
      const added = skills.find((skill) => !state?.skills.some((known) => known.id === skill.id));
      if (!added) setStatusMessage(`"${item.skill.name}" was already in the library. Updates are now checked at its source.${group.trim() ? ` It is in the group "${group.trim()}".` : ""}`);
      else if (detectedAgents.some((agent) => !agent.usesGlobalDirectory)) openSync([added]);
      else if (connectedAgents.length > 0) setStatusMessage(`"${added.name}" is now available to ${connectedAgents.map((agent) => agent.name).join(", ")}.`);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  /** Installs every given skill after one confirmation. Skills that fail stay in the review. */
  async function installStagedSkills(items: StagedSkill[], group = "") {
    const risky = items.filter((item) => item.securityReport.riskLevel === "high").length;
    const warning = risky > 0 ? ` ${risky} of them ${risky === 1 ? "has" : "have"} high-risk findings.` : "";
    if (!await confirm(`Install ${items.length} ${items.length === 1 ? "skill" : "skills"}?${warning} Review the findings before continuing.`, { kind: risky > 0 ? "warning" : "info" })) return;
    setBusy(`Installing ${items.length} ${items.length === 1 ? "skill" : "skills"}...`);
    setError("");
    try {
      const result = await invoke<BatchInstall>("install_staged_skills", { stagedPaths: items.map((item) => item.skill.path), group: group.trim() || undefined });
      setState((current) => current ? { ...current, skills: result.skills } : current);
      const failed = new Set(result.failed.map((item) => item.path));
      const done = new Set(items.map((item) => item.skill.path).filter((path) => !failed.has(path)));
      setStagedSkills((current) => current.filter((entry) => !done.has(entry.skill.path)));
      setSecurityReports(await invoke<SecurityReport[]>("get_security_reports"));
      setCapabilities(await invoke<CapabilityEntry[]>("get_capability_matrix"));
      setView("skills");
      const added = result.skills.filter((skill) => result.installed.includes(skill.id));
      setStatusMessage(`Installed ${added.length} ${added.length === 1 ? "skill" : "skills"}.${result.unchanged > 0 ? ` ${result.unchanged} already in the library.` : ""}${group.trim() && added.length + result.unchanged > 0 ? ` Added to the group "${group.trim()}".` : ""}`);
      if (result.failed.length > 0) setError(`Not installed:\n${result.failed.map((item) => `${item.name}: ${item.error}`).join("\n")}`);
      else if (added.length > 0 && detectedAgents.some((agent) => !agent.usesGlobalDirectory)) openSync(added);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  async function showFolder(path: string) {
    try {
      await revealItemInDir(path);
    } catch (reason) {
      setError(String(reason));
    }
  }

  // Progress belongs to one task, so it must not show up under the next one.
  useEffect(() => setProgress(null), [busy]);

  useEffect(() => {
    refresh().catch((reason) => setError(String(reason)));
    let unlisten: (() => void) | undefined;
    let unlistenStorage: (() => void) | undefined;
    let unlistenAgents: (() => void) | undefined;
    let unlistenProgress: (() => void) | undefined;
    let unlistenProblem: (() => void) | undefined;
    let refreshTimer: number | undefined;
    listen<DownloadProgress>("uasm://download-progress", (event) => setProgress(event.payload))
      .then((stop) => { unlistenProgress = stop; }).catch((reason) => setError(String(reason)));
    listen<string>("uasm://agents-connected", (event) => {
      setStatusMessage(`Connected ${event.payload} to the global directory automatically.`);
    }).then((stop) => { unlistenAgents = stop; }).catch((reason) => setError(String(reason)));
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
    listen<string>("uasm://shortcut-problem", (event) => setError(event.payload))
      .then((stop) => { unlistenProblem = stop; }).catch((reason) => setError(String(reason)));
    listen("uasm://storage-changed", () => {
      if (refreshTimer !== undefined) window.clearTimeout(refreshTimer);
      refreshTimer = window.setTimeout(() => {
        refresh().catch((reason) => setError(String(reason)));
      }, 200);
    }).then((stop) => { unlistenStorage = stop; }).catch((reason) => setError(String(reason)));
    return () => {
      unlisten?.();
      unlistenStorage?.();
      unlistenAgents?.();
      unlistenProgress?.();
      unlistenProblem?.();
      if (refreshTimer !== undefined) window.clearTimeout(refreshTimer);
    };
  }, []);

  async function chooseStorage() {
    if (state?.initialized && !await confirm("Choose a destination for the central library? UASM will copy managed skills and keep the old files in place.")) return;
    const result = await open({ directory: true, multiple: false, title: "Choose your skill library folder" });
    if (typeof result !== "string") return;
    setBusy("Setting up storage...");
    setError("");
    try {
      const firstRun = !state?.initialized && !state?.missingStoragePath;
      const command = state?.initialized ? "move_storage_directory" : "set_storage_directory";
      const next = await invoke<AppState>(command, { path: result });
      if (firstRun) {
        // Choosing the folder is all the user does: agents and their skills follow.
        setBusy("Connecting your agents and collecting their skills...");
        try {
          const connected = await invoke<GlobalSwitchResult>("set_auto_connect", { enabled: setupAutoConnect });
          if (setupAutoConnect) showGlobalSwitchResult(connected);
        } catch (reason) {
          setError(String(reason));
        }
        // Null in builds that cannot start by themselves; the option is not shown there.
        if (startAtLogin !== null) {
          try {
            await invoke<boolean | null>("set_start_at_login", { enabled: setupStartAtLogin });
          } catch (reason) {
            setError(String(reason));
          }
        }
      }
      setState(next);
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
    const url = await ask({ title: "Import from a ZIP URL", message: "The archive must contain a SKILL.md file. It is inspected before you install it.", label: "Archive URL", placeholder: "https://", action: "Continue" });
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

  async function importShareCode() {
    const code = await ask({ title: "Add a shared group", message: "Its skills are downloaded from GitHub and inspected before you install them.", label: "Share code", placeholder: "uasm://group?...", action: "Continue" });
    if (!code?.trim()) return;
    setBusy("Downloading and inspecting the shared group...");
    setError("");
    try {
      const shared = await invoke<{ skills: StagedSkill[]; problems: string[] }>("preview_shared_group", { code });
      setStagedSkills(shared.skills);
      if (shared.problems.length > 0) setError(`Not downloaded:\n${shared.problems.join("\n")}`);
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

  /** With `group`, the file remembers the name of the group for whoever imports it. */
  async function exportSkills(skills: Skill[], group?: string) {
    if (skills.length === 0) return;
    const filename = exportFileName(group ? [group] : skills.map((skill) => skill.name));
    const destination = await save({
      defaultPath: filename,
      filters: [{ name: "ZIP archive", extensions: ["zip"] }],
    });
    if (!destination) return;
    setBusy(`Exporting ${skills.length === 1 ? skills[0].name : `${skills.length} skills`}...`);
    setError("");
    try {
      const path = skills.length === 1 && !group
        ? await invoke<string>("export_skill_zip", { skillPath: skills[0].path, destination })
        : await invoke<string>("export_skill_collection_zip", {
          skillPaths: skills.map((skill) => skill.path),
          destination,
          group,
        });
      setStatusMessage(`Exported ${group ? `the group "${group}"` : skills.length === 1 ? `"${skills[0].name}"` : `${skills.length} skills`} to ${path}`);
      if (skills.length > 1 && !group) setSelectedSkillIds([]);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  async function editSkillCategory(skill: Skill) {
    const category = await ask({
      title: `Category of ${skill.name}`,
      message: "Leave it empty to use the skill's original metadata category.",
      label: "Category",
      value: skill.category,
      action: "Save",
    });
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

  async function saveSkillTags(skill: Skill, tags: string[]) {
    setError("");
    try {
      const skills = await invoke<Skill[]>("set_skill_tags", { skillId: skill.id, tags });
      setState((current) => current ? { ...current, skills } : current);
      setTagSkill(null);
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

  /** Lets agents find skills by themselves; the library stays where it is. */
  async function useOwnFolders() {
    setBusy("Updating agents...");
    setError("");
    try {
      for (const agent of agentsOnGlobalDirectory) {
        await invoke<Agent[]>("set_agent_skill_directory", { agentId: agent.id, path: agent.nativePath });
      }
      setStatusMessage("Agents now use their own folders. Use Sync on a skill to install it for them.");
    } catch (reason) {
      setError(String(reason));
    } finally {
      await refresh().catch((reason) => setError(String(reason)));
      setBusy("");
    }
  }

  /** Shows what connecting these agents to the global directory will do. */
  async function openGlobalSwitch(agents: Agent[]) {
    setBusy("Looking at the agents' skills...");
    setError("");
    try {
      setGlobalSwitch(await invoke<GlobalSwitchPlan>("preview_global_switch", { agentIds: agents.map((agent) => agent.id) }));
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  async function runGlobalSwitch() {
    if (!globalSwitch) return;
    const agentIds = globalSwitch.agents.filter((agent) => !agent.blocked).map((agent) => agent.agentId);
    setBusy("Connecting agents to the global directory...");
    setError("");
    try {
      const result = await invoke<GlobalSwitchResult>("connect_agents_to_global", {
        agentIds,
        importSkills: globalSwitchOptions.importSkills,
        shareAll: globalSwitchOptions.shareAll,
        keepBackup: globalSwitchOptions.keepBackup,
      });
      setGlobalSwitch(null);
      showGlobalSwitchResult(result);
    } catch (reason) {
      setError(String(reason));
    } finally {
      await refresh().catch((reason) => setError(String(reason)));
      setBusy("");
    }
  }

  function showGlobalSwitchResult(result: GlobalSwitchResult) {
    const moved = result.added + result.replaced;
    const parts = [
      result.connected.length > 0 ? `Connected ${result.connected.join(", ")}.` : "No new agent was connected.",
      moved > 0 ? `${moved} ${moved === 1 ? "skill" : "skills"} moved into the library${result.replaced ? ` (${result.replaced} replaced)` : ""}.` : "",
      result.unchanged > 0 ? `${result.unchanged} duplicate ${result.unchanged === 1 ? "copy" : "copies"} merged.` : "",
      result.freedBytes > 0 ? `${formatBytes(result.freedBytes)} freed.` : "",
      result.backupPath ? `Backup (${formatBytes(result.backupBytes)}) kept at ${result.backupPath}.` : "",
    ];
    setStatusMessage(parts.filter(Boolean).join(" "));
    if (result.warnings.length > 0) setError(result.warnings.join("\n"));
  }

  /** Turns automatic connection on or off; turning it on connects the installed agents now. */
  async function setAutoConnect(enabled: boolean) {
    setBusy(enabled ? "Connecting your agents..." : "Updating settings...");
    setError("");
    try {
      const result = await invoke<GlobalSwitchResult>("set_auto_connect", { enabled });
      if (enabled) showGlobalSwitchResult(result);
      else setStatusMessage("New agents are no longer connected automatically. Connected agents stay connected.");
    } catch (reason) {
      setError(String(reason));
    } finally {
      await refresh().catch((reason) => setError(String(reason)));
      setBusy("");
    }
  }

  async function setStartAtLogin(enabled: boolean) {
    setError("");
    try {
      setStartAtLoginState(await invoke<boolean | null>("set_start_at_login", { enabled }));
      setStatusMessage(enabled ? "UASM now starts in the tray when you sign in." : "UASM no longer starts when you sign in.");
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function disconnectAgent(agent: Agent) {
    if (!await confirm(`Disconnect ${agent.name} from the global directory? Its folder gets its own copy of each skill it uses. The library keeps every skill.`)) return;
    setBusy(`Disconnecting ${agent.name}...`);
    setError("");
    try {
      await invoke<Agent[]>("disconnect_agent_from_global", { agentId: agent.id });
      setStatusMessage(`${agent.name} uses its own folder again.`);
    } catch (reason) {
      setError(String(reason));
    } finally {
      await refresh().catch((reason) => setError(String(reason)));
      setBusy("");
    }
  }

  async function setLinkStyle(agent: Agent, style: "mirror" | "link") {
    setBusy(`Updating ${agent.name}...`);
    setError("");
    try {
      const agents = await invoke<Agent[]>("set_global_link_style", { agentId: agent.id, style });
      setState((current) => current ? { ...current, agents } : current);
      setStatusMessage(style === "link" ? `${agent.name} now sees folder links to the library.` : `${agent.name} now sees real files that are stored once.`);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  /** Turns a library skill on or off for one connected agent. */
  async function setGlobalSkill(skill: Skill, agent: Agent, enabled: boolean) {
    setError("");
    try {
      setCapabilities(await invoke<CapabilityEntry[]>("set_global_skill_enabled", { agentId: agent.id, skillId: skill.id, enabled }));
      const next = await invoke<AppState>("get_app_state");
      setState(next);
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function syncGlobalDirectory() {
    setBusy("Synchronizing the global directory...");
    setError("");
    try {
      const report = await invoke<GlobalSyncReport>("sync_global_directory");
      await refresh();
      const changes = report.linked + report.removed + report.adopted + report.repaired;
      setStatusMessage(changes === 0
        ? "Every connected agent is up to date."
        : `Synchronized: ${report.linked} added, ${report.removed} removed, ${report.adopted} taken into the library, ${report.repaired} repaired.`);
      const notes = report.copied > 0
        ? [`${report.copied} ${report.copied === 1 ? "skill was" : "skills were"} copied, because the library's drive doesn't support hard links.`, ...report.problems]
        : report.problems;
      if (notes.length > 0) setError(notes.join("\n"));
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  async function retryStorage() {
    setBusy("Looking for your library...");
    setError("");
    try {
      await refresh();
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
    const name = await ask({ title: "Register an agent", message: "Next, you choose the folder where the agent looks for skills.", label: "Agent name", action: "Choose folder..." });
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

  function openSync(skills: Skill[]) {
    setSyncSkills(skills);
    setSelectedAgents(state?.agents.filter((agent) => agent.detected && !agent.usesGlobalDirectory).map((agent) => agent.id) ?? []);
  }

  async function runSync() {
    if (syncSkills.length === 0) return;
    setBusy(syncSkills.length === 1 ? "Synchronizing skill..." : `Synchronizing ${syncSkills.length} skills...`);
    setError("");
    try {
      for (const skill of syncSkills) {
        const agents = await invoke<Agent[]>("sync_skill", { skillPath: skill.path, agentIds: selectedAgents, mode: syncMode });
        setState((current) => current ? { ...current, agents } : current);
        // If a later skill fails, only those that are left are tried again.
        setSyncSkills((current) => current.filter((item) => item.id !== skill.id));
      }
      setStatusMessage(syncSkills.length === 1 ? `Synchronized "${syncSkills[0].name}".` : `Synchronized ${syncSkills.length} skills.`);
    } catch (reason) {
      setError(String(reason));
    } finally {
      await invoke<CapabilityEntry[]>("get_capability_matrix").then(setCapabilities).catch((reason) => setError(String(reason)));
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
      (query.startsWith("#") && query.length > 1 ? skill.tags.some((tag) => tag.toLowerCase().startsWith(query.slice(1))) : !query || `${skill.name} ${skill.description} ${skill.category} ${skill.author ?? ""} ${skill.compatibility.join(" ")} ${skill.dependencies.join(" ")} ${skill.tags.join(" ")}`.toLowerCase().includes(query))
    );
    const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });
    return skills.sort((left, right) => {
      // Skills without a tag come last.
      if (skillSort === "tag" && (left.tags.length === 0) !== (right.tags.length === 0)) return left.tags.length === 0 ? 1 : -1;
      const leftValue = skillSort === "category" ? left.category : skillSort === "tag" ? left.tags.join(" ") : skillSort === "version" ? left.version ?? "" : left.name;
      const rightValue = skillSort === "category" ? right.category : skillSort === "tag" ? right.tags.join(" ") : skillSort === "version" ? right.version ?? "" : right.name;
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

  return {
    ...mcp,
    ...shortcuts,
    ...libraryTools,
    ...security,
    activeSkillIds,
    prompt,
    statusMessage,
    state,
    view,
    setView,
    search,
    setSearch,
    category,
    setCategory,
    skillSort,
    setSkillSort,
    skillGrouping,
    setSkillGrouping,
    skillLayout,
    setSkillLayout,
    busy,
    error,
    setError,
    syncSkills,
    setSyncSkills,
    tagSkill,
    setTagSkill,
    selectedSkillIds,
    setSelectedSkillIds,
    selectedAgents,
    setSelectedAgents,
    syncMode,
    setSyncMode,
    setStatusMessage,
    setBusy,
    refresh,
    sources,
    sourceName,
    setSourceName,
    sourceUrl,
    setSourceUrl,
    sourceDescription,
    setSourceDescription,
    sourceCategory,
    setSourceCategory,
    githubTokenDraft,
    setGithubTokenDraft,
    githubAuthStatus,
    metadataSkill,
    setMetadataSkill,
    progress,
    showFolder,
    stagedSkills,
    setStagedSkills,
    capabilities,
    activeAgent,
    startAtLogin,
    setStartAtLogin,
    setupStartAtLogin,
    setSetupStartAtLogin,
    setupAutoConnect,
    setSetupAutoConnect,
    setAutoConnect,
    globalSwitch,
    setGlobalSwitch,
    globalSwitchOptions,
    setGlobalSwitchOptions,
    openGlobalSwitch,
    runGlobalSwitch,
    disconnectAgent,
    setLinkStyle,
    setGlobalSkill,
    syncGlobalDirectory,
    connectedAgents,
    unconnectedAgents,
    createBackup,
    restoreBackup,
    addSource,
    removeSource,
    previewSource,
    previewCustomRepository,
    installStagedSkill,
    installStagedSkills,
    chooseStorage,
    importSkill,
    importZipFile,
    importZipUrl,
    importShareCode,
    saveGitHubToken,
    removeGitHubToken,
    exportSkills,
    editSkillCategory,
    saveSkillTags,
    setAgentDirectory,
    useOwnFolders,
    retryStorage,
    configureAgent,
    registerAgent,
    setAgentPresence,
    removeAgent,
    openSync,
    runSync,
    uninstallSkill,
    removeSkill,
    categories,
    activeCategory,
    visibleSkills,
    toggleVisibleSkillSelection,
    agents,
    detectedAgents,
    otherAgents,
    capabilityAgents,
    agentsOnGlobalDirectory,
  };
}

export type Uasm = ReturnType<typeof useUasm>;

/** Props of every view: the window's state, and the library once it is loaded. */
export type ViewProps = { app: Uasm; state: AppState };
