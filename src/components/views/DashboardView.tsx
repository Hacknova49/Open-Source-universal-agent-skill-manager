import { formatBytes } from "../../utils/format";
import type { ViewProps } from "../../hooks/useUasm";
import type { Activity } from "../../types";

export function DashboardView({ app, state, activity }: ViewProps & { activity: Activity[] }) {
  const {
    agentsOnGlobalDirectory,
    busy,
    detectedAgents,
    openGlobalSwitch,
    openLauncher,
    setView,
    unconnectedAgents,
    useOwnFolders,
  } = app;

  return (
    <>
      {agentsOnGlobalDirectory.length > 0 && (
        <div className="global-directory-notice">
          <span><strong>{agentsOnGlobalDirectory.map((agent) => agent.name).join(", ")}</strong> may not find your skills automatically, because UASM is set to use the global directory for them. Most agents only look in their own folder. Connect them, and their own folder leads to the global directory.</span>
          <button className="primary" onClick={() => openGlobalSwitch(agentsOnGlobalDirectory)} disabled={Boolean(busy)}>Connect them</button>
          <button className="secondary" onClick={useOwnFolders} disabled={Boolean(busy)}>Use their own folders</button>
        </div>
      )}
      {agentsOnGlobalDirectory.length === 0 && unconnectedAgents.length > 0 && (
        <div className="global-directory-notice calm">
          <span><strong>Keep every skill in one place.</strong> Connect {unconnectedAgents.map((agent) => agent.name).join(", ")} to the global directory: their skills move into your library, duplicates are merged, and new skills reach them automatically.</span>
          <button className="primary" onClick={() => openGlobalSwitch(unconnectedAgents)} disabled={Boolean(busy)}>Connect to global directory</button>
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
                <span><strong>{agent.name}</strong><small>{agent.skillCount} {agent.skillCount === 1 ? "skill" : "skills"} · {agent.connected ? "global directory, connected" : agent.usesGlobalDirectory ? "global directory" : "own directory"}</small></span>
              </div>
            ))}
          </div>
        </section>
        {activity.length > 0 && (
          <section className="panel activity-panel">
            <div className="panel-heading"><h2>Recent activity</h2></div>
            <ul className="activity-list">
              {activity.map((item) => {
                const date = new Date(item.happenedAt * 1000);
                return <li key={item.id}><span>{item.detail}</span><time dateTime={date.toISOString()}>{date.toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" })}</time></li>;
              })}
            </ul>
          </section>
        )}
      </div>
    </>
  );
}
