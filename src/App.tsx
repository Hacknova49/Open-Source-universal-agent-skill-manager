import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import "./App.css";

type Agent = {
  id: string;
  name: string;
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
};

type AppState = {
  initialized: boolean;
  storagePath: string | null;
  agents: Agent[];
  skills: Skill[];
};

type View = "dashboard" | "skills" | "agents";

function App() {
  const [state, setState] = useState<AppState | null>(null);
  const [view, setView] = useState<View>("dashboard");
  const [search, setSearch] = useState("");
  const [category, setCategory] = useState("All");
  const [busy, setBusy] = useState("");
  const [error, setError] = useState("");
  const [selectedSkill, setSelectedSkill] = useState<Skill | null>(null);
  const [selectedAgents, setSelectedAgents] = useState<string[]>([]);
  const [syncMode, setSyncMode] = useState<"copy" | "link">("copy");

  async function refresh() {
    const next = await invoke<AppState>("get_app_state");
    setState(next);
  }

  useEffect(() => {
    refresh().catch((reason) => setError(String(reason)));
  }, []);

  async function chooseStorage() {
    const result = await open({ directory: true, multiple: false, title: "Choose central skill storage" });
    if (typeof result !== "string") return;
    setBusy("Setting up storage...");
    setError("");
    try {
      const next = await invoke<AppState>("set_storage_directory", { path: result });
      setState(next);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  async function importSkill() {
    const result = await open({ directory: true, multiple: false, title: "Select a skill folder" });
    if (typeof result !== "string") return;
    setBusy("Importing skill...");
    setError("");
    try {
      const skills = await invoke<Skill[]>("import_skill", { sourcePath: result });
      await refresh();
      setState((current) => current ? { ...current, skills } : current);
      setView("skills");
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  async function downloadSkill() {
    const url = window.prompt("Enter a ZIP archive URL containing SKILL.md:");
    if (!url?.trim()) return;
    setBusy("Downloading skill...");
    setError("");
    try {
      const skills = await invoke<Skill[]>("download_skill", { url: url.trim() });
      await refresh();
      setState((current) => current ? { ...current, skills } : current);
      setView("skills");
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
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
      setSelectedSkill(null);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  async function removeSkill(skill: Skill) {
    if (!window.confirm(`Remove "${skill.name}" from central storage?`)) return;
    setBusy("Removing skill...");
    setError("");
    try {
      const skills = await invoke<Skill[]>("remove_skill", { skillPath: skill.path });
      setState((current) => current ? { ...current, skills } : current);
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
    return (state?.skills ?? []).filter((skill) =>
      (category === "All" || skill.category === category) &&
      (!query || `${skill.name} ${skill.description} ${skill.category}`.toLowerCase().includes(query))
    );
  }, [state?.skills, search, category]);

  if (!state) {
    return <div className="loading"><span className="spinner" />Loading UASM...</div>;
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
            <h1>{view === "dashboard" ? "Dashboard" : view === "skills" ? "Skill Explorer" : "Coding Agents"}</h1>
          </div>
          <div className="actions">
            <button className="secondary" onClick={downloadSkill} disabled={Boolean(busy)}>Download ZIP</button>
            <button className="primary" onClick={importSkill} disabled={Boolean(busy)}>+ Import skill</button>
          </div>
        </header>

        {busy && <div className="progress">{busy}</div>}
        {error && <div className="alert inline">{error}<button onClick={() => setError("")}>×</button></div>}

        {view === "dashboard" && (
          <>
            <div className="metrics">
              <article><span>Central skills</span><strong>{state.skills.length}</strong></article>
              <article><span>Detected agents</span><strong>{state.agents.filter((agent) => agent.detected).length}</strong></article>
              <article><span>Managed directories</span><strong>{state.agents.filter((agent) => agent.manualPath).length}</strong></article>
            </div>
            <div className="dashboard-grid">
              <section className="panel">
                <div className="panel-heading"><h2>Recent skills</h2><button onClick={() => setView("skills")}>View all</button></div>
                {state.skills.length === 0 ? (
                  <div className="empty"><strong>No skills yet</strong><p>Import an existing skill or download a ZIP archive.</p></div>
                ) : (
                  <div className="skill-list compact">
                    {state.skills.slice(0, 5).map((skill) => (
                      <button className="skill-row" key={skill.id} onClick={() => openSync(skill)}>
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
            </div>
            {visibleSkills.length === 0 ? (
              <div className="empty large"><strong>No skills match this view</strong><p>Import a folder containing SKILL.md or download a ZIP archive.</p></div>
            ) : (
              <div className="skill-grid">
                {visibleSkills.map((skill) => (
                  <article className="skill-card" key={skill.id}>
                    <div className="card-top"><span className="skill-icon">{skill.name.charAt(0).toUpperCase()}</span><span className="tag">{skill.category}</span></div>
                    <h3>{skill.name}</h3>
                    <p>{skill.description}</p>
                    <div className="card-actions">
                      <button className="secondary" onClick={() => removeSkill(skill)}>Remove</button>
                      <button className="primary" onClick={() => openSync(skill)}>Sync</button>
                    </div>
                  </article>
                ))}
              </div>
            )}
          </>
        )}

        {view === "agents" && (
          <div className="agent-grid">
            {state.agents.map((agent) => (
              <article className="agent-card" key={agent.id}>
                <div className="agent-card-head">
                  <span className={agent.detected ? "status-dot on" : "status-dot"} />
                  <h3>{agent.name}</h3>
                  <span className={agent.detected ? "tag success" : "tag"}>{agent.detected ? "Detected" : "Not detected"}</span>
                </div>
                <dl>
                  <div><dt>Configuration</dt><dd>{agent.configPath ? "Available" : "Unknown"}</dd></div>
                  <div><dt>Skills found</dt><dd>{agent.skillCount}</dd></div>
                  <div><dt>Integration</dt><dd>{agent.supportsNativeSkills ? "Native skill directory" : "Extension storage"}</dd></div>
                </dl>
                <div className="path-box" title={agent.skillPath ?? ""}>{agent.manualPath ? "Manual: " : ""}{agent.skillPath || "Not configured"}</div>
                <button className="secondary wide" onClick={() => configureAgent(agent)}>Configure skill directory</button>
              </article>
            ))}
          </div>
        )}
      </section>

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
              <button className={syncMode === "link" ? "active" : ""} onClick={() => setSyncMode("link")}><strong>Directory junction</strong><small>One local source of truth</small></button>
            </div>
            <div className="dialog-actions"><button className="secondary" onClick={() => setSelectedSkill(null)}>Cancel</button><button className="primary" onClick={runSync} disabled={busy !== "" || selectedAgents.length === 0}>Sync skill</button></div>
          </section>
        </div>
      )}
    </main>
  );
}

export default App;
