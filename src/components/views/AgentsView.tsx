import { undetectedReason } from "../../utils/agents";
import type { ViewProps } from "../../hooks/useUasm";

export function AgentsView({ app }: ViewProps) {
  const {
    busy,
    configureAgent,
    detectedAgents,
    otherAgents,
    removeAgent,
    setAgentDirectory,
    setAgentPresence,
  } = app;

  return (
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
            {agent.usesGlobalDirectory && <p className="directory-warning">Most agents don't look in the global directory by themselves.</p>}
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
  );
}
