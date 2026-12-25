import "./App.css";
import type { View } from "./types";
import { Icon } from "./components/Icon";
import { GlobalSwitchDialog } from "./components/dialogs/GlobalSwitchDialog";
import { CommandPalette } from "./components/dialogs/CommandPalette";
import { LauncherDialog } from "./components/dialogs/LauncherDialog";
import { MetadataDialog } from "./components/dialogs/MetadataDialog";
import { PresetDialog } from "./components/dialogs/PresetDialog";
import { SecurityReportDialog } from "./components/dialogs/SecurityReportDialog";
import { SkillDocumentDialog } from "./components/dialogs/SkillDocumentDialog";
import { StagedSkillsDialog } from "./components/dialogs/StagedSkillsDialog";
import { SyncDialog } from "./components/dialogs/SyncDialog";
import { UpdatesDialog } from "./components/dialogs/UpdatesDialog";
import { AgentsView } from "./components/views/AgentsView";
import { BackupView } from "./components/views/BackupView";
import { CapabilitiesView } from "./components/views/CapabilitiesView";
import { DashboardView } from "./components/views/DashboardView";
import { HealthView } from "./components/views/HealthView";
import { McpView } from "./components/views/McpView";
import { PresetsView } from "./components/views/PresetsView";
import { ProjectsView } from "./components/views/ProjectsView";
import { SecurityView } from "./components/views/SecurityView";
import { SettingsView } from "./components/views/SettingsView";
import { ShortcutsView } from "./components/views/ShortcutsView";
import { SkillsView } from "./components/views/SkillsView";
import { SourcesView } from "./components/views/SourcesView";
import { useActivity } from "./hooks/useActivity";
import { useCli } from "./hooks/useCli";
import { useGitBackup } from "./hooks/useGitBackup";
import { useHealth } from "./hooks/useHealth";
import { useProjects } from "./hooks/useProjects";
import { useUasm } from "./hooks/useUasm";

const VIEWS: { id: View; label: string; title: string; subtitle: string }[] = [
  { id: "dashboard", label: "Dashboard", title: "Dashboard", subtitle: "Your skill library and coding agents at a glance" },
  { id: "skills", label: "Skills", title: "Skill Explorer", subtitle: "Search, inspect and share the skills in your library" },
  { id: "presets", label: "Presets", title: "Presets", subtitle: "Groups of skills you turn on for an agent with one click" },
  { id: "projects", label: "Projects", title: "Project Skills", subtitle: "Skills that belong to one code project" },
  { id: "agents", label: "Agents", title: "Coding Agents", subtitle: "Agents installed on this computer and where they find skills" },
  { id: "shortcuts", label: "Shortcuts", title: "Shortcuts", subtitle: "Open skills from anywhere with the keyboard" },
  { id: "sources", label: "Sources", title: "Skill Sources", subtitle: "Find new skills and preview them before installing" },
  { id: "health", label: "Health", title: "Skill Health", subtitle: "What your skills cost, which ones overlap, and how to improve them" },
  { id: "security", label: "Security", title: "Security Center", subtitle: "Check skills for risky instructions and commands" },
  { id: "mcp", label: "MCP Servers", title: "MCP Servers", subtitle: "Manage the servers in your MCP configuration files" },
  { id: "capabilities", label: "Capabilities", title: "Capability Explorer", subtitle: "See which agent can use which skill" },
  { id: "backup", label: "Git Backup", title: "Git Backup", subtitle: "Keep your library in a private repository and on all your computers" },
  { id: "settings", label: "Settings", title: "Settings", subtitle: "Library location, backup and restore" },
];
function App() {
  const app = useUasm();
  const partOptions = {
    state: app.state, view: app.view, setBusy: app.setBusy, setError: app.setError,
    setStatusMessage: app.setStatusMessage, refresh: app.refresh,
  };
  const { activity } = useActivity(partOptions);
  const health = useHealth(partOptions);
  const projects = useProjects(partOptions);
  const gitBackup = useGitBackup(partOptions);
  const cli = useCli(partOptions);
  const {
    busy,
    checkSkillUpdates,
    chooseStorage,
    detectedAgents,
    error,
    exportSkills,
    importSkill,
    importZipFile,
    importZipUrl,
    registerAgent,
    retryStorage,
    selectedSkillIds,
    setError,
    setPresetDraft,
    setSetupAutoConnect,
    setSetupStartAtLogin,
    setupAutoConnect,
    setupStartAtLogin,
    startAtLogin,
    setStatusMessage,
    statusMessage,
    setView,
    state,
    view,
  } = app;

  if (!state) {
    return <div className="loading"><span className="spinner" />{error || "Loading UASM..."}</div>;
  }

  if (state.missingStoragePath) {
    return (
      <main className="setup">
        <section className="setup-card">
          <div className="brand-mark">U</div>
          <p className="eyebrow">UNIVERSAL AGENT SKILL MANAGER</p>
          <h1>Your skill library can't be found</h1>
          <p className="setup-copy">
            UASM expected it at <strong>{state.missingStoragePath}</strong>. If it is on an external or network drive, reconnect the drive and try again. If the folder was moved, choose its new location.
          </p>
          <button className="primary wide" onClick={retryStorage} disabled={Boolean(busy)}>{busy || "Try again"}</button>
          <button className="secondary wide" onClick={chooseStorage} disabled={Boolean(busy)}>Choose another folder</button>
          {error && <div className="alert">{error}</div>}
        </section>
      </main>
    );
  }

  if (!state.initialized) {
    return (
      <main className="setup">
        <section className="setup-card">
          <div className="brand-mark">U</div>
          <p className="eyebrow">UNIVERSAL AGENT SKILL MANAGER</p>
          <h1>Choose where to keep your skills</h1>
          <p className="setup-copy">
            This folder is your global directory. Choose it once: UASM collects the skills your coding agents already have, stores each one here, and keeps every agent in step.
          </p>
          <p className="setup-copy">
            {detectedAgents.length > 0
              ? <>Found on this computer: <strong>{detectedAgents.map((agent) => agent.name).join(", ")}</strong>.</>
              : "No coding agents found yet. UASM connects them when you install them."}
          </p>
          <label className="setup-option">
            <input type="checkbox" checked={setupAutoConnect} onChange={(event) => setSetupAutoConnect(event.target.checked)} />
            <span><strong>Connect my agents automatically</strong><small>Each agent's skill folder becomes a link to the global directory. The original skills are kept in its Backups folder.</small></span>
          </label>
          {startAtLogin !== null && (
            <label className="setup-option">
              <input type="checkbox" checked={setupStartAtLogin} onChange={(event) => setSetupStartAtLogin(event.target.checked)} />
              <span><strong>Start UASM when I sign in</strong><small>It starts hidden in the tray and keeps your agents in step. You can turn this off in Settings.</small></span>
            </label>
          )}
          <button className="primary wide" onClick={chooseStorage} disabled={Boolean(busy)}>
            {busy || "Choose library folder"}
          </button>
          {error && <div className="alert">{error}</div>}
        </section>
      </main>
    );
  }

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
            {view === "skills" && selectedSkillIds.length > 0 && <button className="secondary" onClick={() => setPresetDraft({ id: null, name: "", skillIds: selectedSkillIds })} disabled={Boolean(busy)}>Save as preset</button>}
            {view === "skills" && <button className="secondary" onClick={checkSkillUpdates} disabled={Boolean(busy)}>Check for updates</button>}
            {view === "presets" && <button className="primary" onClick={() => setPresetDraft({ id: null, name: "", skillIds: [] })} disabled={Boolean(busy) || state.skills.length === 0}>+ New preset</button>}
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

        {view === "dashboard" && <DashboardView app={app} state={state} activity={activity} />}
        {view === "skills" && <SkillsView app={app} state={state} />}
        {view === "presets" && <PresetsView app={app} state={state} />}
        {view === "projects" && <ProjectsView part={projects} app={app} state={state} />}
        {view === "health" && <HealthView part={health} app={app} state={state} />}
        {view === "backup" && <BackupView part={gitBackup} app={app} state={state} />}
        {view === "agents" && <AgentsView app={app} state={state} />}
        {view === "shortcuts" && <ShortcutsView app={app} state={state} />}
        {view === "capabilities" && <CapabilitiesView app={app} state={state} />}
        {view === "mcp" && <McpView app={app} state={state} />}
        {view === "sources" && <SourcesView app={app} state={state} />}
        {view === "security" && <SecurityView app={app} state={state} />}
        {view === "settings" && <SettingsView app={app} state={state} cli={cli} />}
      </section>

      <StagedSkillsDialog app={app} state={state} />
      <SecurityReportDialog app={app} state={state} />
      <MetadataDialog app={app} state={state} />
      <SyncDialog app={app} state={state} />
      <GlobalSwitchDialog app={app} state={state} />
      <PresetDialog app={app} state={state} />
      <UpdatesDialog app={app} state={state} />
      <LauncherDialog app={app} state={state} />
      <SkillDocumentDialog app={app} state={state} />
      <CommandPalette app={app} state={state} views={VIEWS} />
    </main>
  );
}

export default App;
