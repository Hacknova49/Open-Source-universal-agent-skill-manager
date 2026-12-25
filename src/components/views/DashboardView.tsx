import { formatBytes } from "../../utils/format";
import type { ViewProps } from "../../hooks/useUasm";

export function DashboardView({ app, state }: ViewProps) {
  const {
    agentsOnGlobalDirectory,
    busy,
    detectedAgents,
    openLauncher,
    setView,
    useOwnFolders,
  } = app;

  return (
    <>
      {agentsOnGlobalDirectory.length > 0 && (
        <div className="global-directory-notice">
          <span><strong>{agentsOnGlobalDirectory.map((agent) => agent.name).join(", ")}</strong> may not find your skills automatically, because UASM is set to use the global directory for them. Most agents only look in their own folder.</span>
          <button className="secondary" onClick={useOwnFolders} disabled={Boolean(busy)}>Use their own folders</button>
        </div>
      )}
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
  );
}
