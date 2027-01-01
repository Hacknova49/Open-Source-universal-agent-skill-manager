import { useEffect, useRef, useState } from "react";
import { ChevronDown, ChevronRight, CircleCheck, Moon, Plus, Search, Sun, X } from "lucide-react";
import "./styles/index.css";
import type { View } from "./types";
import { Icon } from "./components/Icon";
import { GlobalSwitchDialog } from "./components/dialogs/GlobalSwitchDialog";
import { CommandPalette } from "./components/dialogs/CommandPalette";
import { LauncherDialog } from "./components/dialogs/LauncherDialog";
import { MetadataDialog } from "./components/dialogs/MetadataDialog";
import { PresetDialog } from "./components/dialogs/PresetDialog";
import { PromptDialog } from "./components/dialogs/PromptDialog";
import { SecurityReportDialog } from "./components/dialogs/SecurityReportDialog";
import { SkillDocumentDialog } from "./components/dialogs/SkillDocumentDialog";
import { StagedSkillsDialog } from "./components/dialogs/StagedSkillsDialog";
import { SyncDialog } from "./components/dialogs/SyncDialog";
import { TagsDialog } from "./components/dialogs/TagsDialog";
import { UpdatesDialog } from "./components/dialogs/UpdatesDialog";
import { Menu } from "./components/ui/Menu";
import { WindowFrame } from "./components/ui/WindowFrame";
import { Alert, Spinner } from "./components/ui/controls";
import { AgentsView } from "./components/views/AgentsView";
import { BackupView } from "./components/views/BackupView";
import { CapabilitiesView } from "./components/views/CapabilitiesView";
import { DashboardView } from "./components/views/DashboardView";
import { HealthView } from "./components/views/HealthView";
import { McpView } from "./components/views/McpView";
import { GroupsView, PresetsView } from "./components/views/PresetsView";
import { ProjectsView } from "./components/views/ProjectsView";
import { SecurityView } from "./components/views/SecurityView";
import { SettingsView } from "./components/views/SettingsView";
import { SetupView } from "./components/views/SetupView";
import { ShortcutsView } from "./components/views/ShortcutsView";
import { SkillsView } from "./components/views/SkillsView";
import { SourcesView } from "./components/views/SourcesView";
import { useActivity } from "./hooks/useActivity";
import { useCli } from "./hooks/useCli";
import { useGitBackup } from "./hooks/useGitBackup";
import { useHealth } from "./hooks/useHealth";
import { useProjects } from "./hooks/useProjects";
import { useTheme } from "./hooks/useTheme";
import { useUasm } from "./hooks/useUasm";
import { describeProgress } from "./utils/format";

const VIEWS: { id: View; label: string; title: string; subtitle: string }[] = [
  { id: "dashboard", label: "Dashboard", title: "Dashboard", subtitle: "Your skill library and coding agents at a glance" },
  { id: "skills", label: "Skills", title: "Skill Explorer", subtitle: "Search, inspect and share the skills in your library" },
  { id: "groups", label: "Groups", title: "Skill Groups", subtitle: "Skills that belong together, switched on or off at once" },
  { id: "presets", label: "Presets", title: "Presets", subtitle: "Groups of skills you turn on for an agent with one click" },
  { id: "projects", label: "Projects", title: "Project Skills", subtitle: "Skills that belong to one code project" },
  { id: "agents", label: "Agents", title: "Coding Agents", subtitle: "Agents installed on this computer and where they find skills" },
  { id: "capabilities", label: "Capabilities", title: "Capability Explorer", subtitle: "See which agent can use which skill" },
  { id: "mcp", label: "MCP Servers", title: "MCP Servers", subtitle: "Manage the servers in your MCP configuration files" },
  { id: "shortcuts", label: "Shortcuts", title: "Shortcuts", subtitle: "Bring skills into any chat with the keyboard" },
  { id: "sources", label: "Sources", title: "Skill Sources", subtitle: "Find new skills and preview them before installing" },
  { id: "health", label: "Health", title: "Skill Health", subtitle: "What your skills cost, which ones overlap, and how to improve them" },
  { id: "security", label: "Security", title: "Security Center", subtitle: "What needs a look, and what you can do about it" },
  { id: "backup", label: "Git Backup", title: "Git Backup", subtitle: "Keep your library in a private repository and on all your computers" },
  { id: "settings", label: "Settings", title: "Settings", subtitle: "Library location, backup and restore" },
];
const page = (id: View) => VIEWS.find((item) => item.id === id)!;
const MAIN = (["dashboard", "skills", "groups", "agents", "sources", "projects"] as View[]).map(page);
const MORE = (["presets", "capabilities", "mcp", "shortcuts", "health", "security", "backup"] as View[]).map(page);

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
  const { dark, setTheme } = useTheme();
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [moreOpen, setMoreOpen] = useState(false);
  const content = useRef<HTMLDivElement>(null);
  const {
    busy,
    checkSkillUpdates,
    error,
    exportSkills,
    importShareCode,
    importSkill,
    importZipFile,
    importZipUrl,
    progress,
    registerAgent,
    selectedSkillIds,
    setError,
    setPresetDraft,
    setStatusMessage,
    statusMessage,
    setView,
    state,
    view,
  } = app;

  useEffect(() => {
    if (content.current) content.current.scrollTop = 0;
  }, [view]);

  if (!state) {
    return <><WindowFrame onError={setError} /><div className="loading">{error ? <Alert>{error}</Alert> : <><Spinner />Loading UASM...</>}</div></>;
  }
  if (!state.initialized || state.missingStoragePath) return <><WindowFrame onError={setError} /><SetupView app={app} state={state} /></>;

  const currentView = page(view);
  const showMore = moreOpen || MORE.includes(currentView);
  const link = ({ id, label }: { id: View; label: string }) => (
    <button type="button" key={id} className={view === id ? "nav-item active" : "nav-item"} aria-current={view === id ? "page" : undefined} title={label} onClick={() => setView(id)}>
      <Icon name={id} small /><span>{label}</span>
    </button>
  );

  return (
    <main className="app-shell">
      <WindowFrame onError={setError} />
      <aside className="sidebar">
        <div className="sidebar-top" data-tauri-drag-region><img src="/logo.svg" alt="" draggable={false} data-tauri-drag-region /><span data-tauri-drag-region>UASM</span></div>
        <button type="button" className="sidebar-search" aria-label="Quick search" aria-keyshortcuts="Control+K" onClick={() => setPaletteOpen(true)}>
          <Search aria-hidden /><span>Quick search</span><kbd>Ctrl K</kbd>
        </button>
        <nav aria-label="Pages">
          {MAIN.map(link)}
          <button type="button" className="nav-item more-toggle" aria-expanded={showMore} aria-label="More pages" title="More pages" disabled={MORE.includes(currentView)} onClick={() => setMoreOpen(!moreOpen)}><ChevronRight aria-hidden /><span>More</span></button>
          {showMore && MORE.map(link)}
        </nav>
        <div className="nav-end">
          {link(page("settings"))}
          <button type="button" className="icon-button" aria-label={dark ? "Use light mode" : "Use dark mode"} title={dark ? "Use light mode" : "Use dark mode"} onClick={() => setTheme(dark ? "light" : "dark")}>{dark ? <Sun aria-hidden /> : <Moon aria-hidden />}</button>
        </div>
      </aside>

      <section className="content">
        <header className="topbar" data-tauri-drag-region>
          <div data-tauri-drag-region>
            <h1 data-tauri-drag-region title={currentView.subtitle}>{currentView.title}</h1>
          </div>
          <div className="actions">
            {view === "skills" && selectedSkillIds.length > 0 && <>
              <button type="button" className="secondary" onClick={() => exportSkills(state.skills.filter((skill) => selectedSkillIds.includes(skill.id)))} disabled={Boolean(busy)}>Export selected ({selectedSkillIds.length})</button>
              <button type="button" className="secondary" onClick={() => setPresetDraft({ kind: "group", id: null, name: "", skillIds: selectedSkillIds })} disabled={Boolean(busy)}>Add to group</button>
              <button type="button" className="secondary" onClick={() => setPresetDraft({ kind: "preset", id: null, name: "", skillIds: selectedSkillIds })} disabled={Boolean(busy)}>Save as preset</button>
            </>}
            {view === "skills" && <button type="button" className="secondary" onClick={checkSkillUpdates} disabled={Boolean(busy)}>Check for updates</button>}
            {view === "groups" && <Menu
              label="Add a shared group"
              className="secondary"
              icon={<>Add shared<ChevronDown aria-hidden /></>}
              disabled={Boolean(busy)}
              items={[
                { label: "From a share code...", run: importShareCode },
                { label: "From a ZIP file...", run: importZipFile },
              ]}
            />}
            {view === "groups" && <button type="button" className="primary" onClick={() => setPresetDraft({ kind: "group", id: null, name: "", skillIds: [] })} disabled={Boolean(busy) || state.skills.length === 0}><Plus aria-hidden />New group</button>}
            {view === "presets" && <button type="button" className="primary" onClick={() => setPresetDraft({ kind: "preset", id: null, name: "", skillIds: [] })} disabled={Boolean(busy) || state.skills.length === 0}><Plus aria-hidden />New preset</button>}
            {view === "agents" && <button type="button" className="primary" onClick={registerAgent} disabled={Boolean(busy)}><Plus aria-hidden />Register agent</button>}
            {(view === "dashboard" || view === "skills") && (
              <span className="button-pair">
                <button type="button" className="primary" onClick={importSkill} disabled={Boolean(busy)}><Plus aria-hidden />Import skill</button>
                <Menu
                  label="More ways to import"
                  className="primary"
                  icon={<ChevronDown aria-hidden />}
                  disabled={Boolean(busy)}
                  items={[
                    { label: "Import skill folder...", run: importSkill },
                    { label: "Import ZIP file...", run: importZipFile },
                    { label: "Import from ZIP URL...", run: importZipUrl },
                    { label: "Import from share code...", run: importShareCode },
                  ]}
                />
              </span>
            )}
          </div>
        </header>

        <div className="scroll" ref={content}>
        {error && <div className="page-alert"><Alert onDismiss={() => setError("")}>{error}</Alert></div>}

        <div className="page" key={view}>
          {view === "dashboard" && <DashboardView app={app} state={state} activity={activity} />}
          {view === "skills" && <SkillsView app={app} state={state} />}
          {view === "groups" && <GroupsView app={app} state={state} />}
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
        </div>
        </div>
      </section>

      {statusMessage && <div className="toast" role="status"><CircleCheck aria-hidden /><span>{statusMessage}</span><button type="button" className="icon-button" aria-label="Dismiss message" onClick={() => setStatusMessage("")}><X aria-hidden /></button></div>}
      {busy && <div className="toast busy" role="status"><Spinner /><span>{busy}{progress && <small aria-live="off">{describeProgress(progress)}{progress.total ? <progress aria-label="Progress" value={progress.done} max={progress.total} /> : null}</small>}</span></div>}

      <StagedSkillsDialog app={app} state={state} />
      <SecurityReportDialog app={app} state={state} />
      <MetadataDialog app={app} state={state} />
      <SyncDialog app={app} state={state} />
      <TagsDialog app={app} state={state} />
      <GlobalSwitchDialog app={app} state={state} />
      <PresetDialog app={app} state={state} />
      <UpdatesDialog app={app} state={state} />
      <LauncherDialog app={app} state={state} />
      <SkillDocumentDialog app={app} state={state} />
      <PromptDialog app={app} />
      <CommandPalette app={app} state={state} views={VIEWS} open={paletteOpen} setOpen={setPaletteOpen} />
    </main>
  );
}

export default App;
