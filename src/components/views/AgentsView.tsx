import { undetectedReason } from "../../utils/agents";
import type { ViewProps } from "../../hooks/useUasm";

export function AgentsView({ app }: ViewProps) {
  const {
    busy,
    configureAgent,
    connectedAgents,
    detectedAgents,
    disconnectAgent,
    openGlobalSwitch,
    otherAgents,
    removeAgent,
    setAgentDirectory,
    setAgentPresence,
    setLinkStyle,
    syncGlobalDirectory,
    unconnectedAgents,
  } = app;

  return (
    <>
      {detectedAgents.length === 0 && <div className="empty large"><strong>No coding agents found</strong><p>Install one, or mark an agent below as installed.</p></div>}
      {detectedAgents.length > 0 && (
        <div className="global-directory-notice calm">
          <span>
            <strong>Global directory: {connectedAgents.length} of {detectedAgents.length} {detectedAgents.length === 1 ? "agent" : "agents"} connected.</strong>{" "}
            A connected agent finds every library skill in its own folder, and each skill is stored only once.
          </span>
          {connectedAgents.length > 0 && <button className="secondary" onClick={syncGlobalDirectory} disabled={Boolean(busy)}>Synchronize now</button>}
          {unconnectedAgents.length > 0 && <button className="primary" onClick={() => openGlobalSwitch(unconnectedAgents)} disabled={Boolean(busy)}>Connect {unconnectedAgents.length === detectedAgents.length ? "all agents" : `${unconnectedAgents.length} more`}</button>}
        </div>
      )}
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
              <div><dt>Skill directory</dt><dd>{agent.connected ? "Global · connected" : agent.usesGlobalDirectory ? "Global · not connected" : agent.manualPath && agent.manualPath !== agent.nativePath ? "Custom" : "Agent's own folder"}</dd></div>
              {agent.connected && <div><dt>Skills appear as</dt><dd>{agent.linkStyle === "link" ? "Folder links" : agent.copiedSkills > 0 ? "Real files, copied" : "Real files, stored once"}</dd></div>}
            </dl>
            <div className="path-box" title={agent.skillPath ?? ""}>{agent.skillPath || "Not configured"}</div>
            {agent.connected && !agent.connectionProblem && <p className="directory-ok">{agent.name}'s own folder is linked to this folder.</p>}
            {agent.connectionProblem && <p className="directory-warning">{agent.connectionProblem}</p>}
            {agent.connected && agent.copiedSkills > 0 && <p className="directory-warning">The library's drive doesn't support hard links, so {agent.copiedSkills} {agent.copiedSkills === 1 ? "skill is a copy" : "skills are copies"} here and take their space twice. Folder links avoid that.</p>}
            {agent.usesGlobalDirectory && !agent.connected && <p className="directory-warning">{agent.name} doesn't look in the global directory by itself. Connect it so it finds your skills.</p>}
            {agent.connected
              ? <button className="secondary wide" onClick={syncGlobalDirectory} disabled={Boolean(busy)}>{agent.connectionProblem ? "Repair connection" : "Synchronize now"}</button>
              : <button className="primary wide" onClick={() => openGlobalSwitch([agent])} disabled={Boolean(busy)}>Connect to global directory</button>}
            {agent.connected && <button className="text-button directory-option" title="Real files work with every agent. Folder links apply edits at once, but some agents skip them." onClick={() => setLinkStyle(agent, agent.linkStyle === "link" ? "mirror" : "link")} disabled={Boolean(busy)}>{agent.linkStyle === "link" ? "Show skills as real files" : "Show skills as folder links"}</button>}
            {agent.connected && <button className="text-button directory-option" onClick={() => disconnectAgent(agent)} disabled={Boolean(busy)}>Disconnect, use its own folder</button>}
            {!agent.connected && <button className="text-button directory-option" onClick={() => configureAgent(agent)} disabled={Boolean(busy)}>Choose custom directory</button>}
            {!agent.connected && agent.nativePath && agent.skillPath !== agent.nativePath && <button className="text-button directory-option" title={agent.nativePath} onClick={() => setAgentDirectory(agent, agent.nativePath)} disabled={Boolean(busy)}>Use {agent.name}'s own folder</button>}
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
