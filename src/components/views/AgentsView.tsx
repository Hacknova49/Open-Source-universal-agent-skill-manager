import { undetectedReason } from "../../utils/agents";
import type { ViewProps } from "../../hooks/useUasm";
import { AgentLogo } from "../ui/AgentLogo";
import { Hint } from "../ui/Hint";
import { Menu } from "../ui/Menu";

export function AgentsView({ app }: ViewProps) {
  const {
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
  const busy = Boolean(app.busy);

  return (
    <>
      {detectedAgents.length === 0 && <div className="empty large"><strong>No coding agents found</strong><p>Install one, or mark an agent below as installed.</p></div>}
      {detectedAgents.length > 0 && (
        <div className="toolbar spread">
          <div>{connectedAgents.length} of {detectedAgents.length} connected <Hint label="connected agents">A connected agent finds every library skill in its own folder, and each skill is stored only once.</Hint></div>
          <span className="actions">
            {connectedAgents.length > 0 && <button type="button" className="secondary" onClick={syncGlobalDirectory} disabled={busy}>Synchronize now</button>}
            {unconnectedAgents.length > 0 && <button type="button" className="primary" onClick={() => openGlobalSwitch(unconnectedAgents)} disabled={busy}>Connect all</button>}
          </span>
        </div>
      )}
      <div className="cards">
        {detectedAgents.map((agent) => (
          <article className="card" key={agent.id}>
            <div className="card-head">
              <AgentLogo agent={agent} />
              <span className="card-title"><h3>{agent.name}</h3><small>{agent.skillCount} {agent.skillCount === 1 ? "skill" : "skills"}</small></span>
              {agent.connected
                ? <span className="tag success">Connected</span>
                : <button type="button" className="secondary" aria-label={`Connect ${agent.name} to the global directory`} onClick={() => openGlobalSwitch([agent])} disabled={busy}>Connect</button>}
              <Menu
                label={`More actions for ${agent.name}`}
                disabled={busy}
                items={[
                  agent.connected && {
                    label: agent.linkStyle === "link" ? "Show skills as real files" : "Show skills as folder links",
                    title: "Real files work with every agent. Folder links apply edits at once, but some agents skip them.",
                    run: () => setLinkStyle(agent, agent.linkStyle === "link" ? "mirror" : "link"),
                  },
                  agent.connected && { label: "Disconnect, use its own folder...", run: () => disconnectAgent(agent) },
                  !agent.connected && { label: "Choose custom directory...", run: () => configureAgent(agent) },
                  !agent.connected && agent.nativePath !== null && agent.skillPath !== agent.nativePath && { label: "Use the agent's own folder", title: agent.nativePath, run: () => setAgentDirectory(agent, agent.nativePath) },
                  !agent.custom && { label: "Not installed? Hide", run: () => setAgentPresence(agent, agent.presence === "shown" ? null : "hidden") },
                  agent.custom && { label: "Remove agent...", danger: true, run: () => removeAgent(agent) },
                ]}
              />
            </div>
            {agent.connectionProblem && <>
              <p className="warning-text">{agent.connectionProblem}</p>
              {agent.connected && <button type="button" className="secondary" onClick={syncGlobalDirectory} disabled={busy}>Repair connection</button>}
            </>}
            {agent.usesGlobalDirectory && !agent.connected && <p className="warning-text">Connect it so it finds your skills.</p>}
            <details className="more">
              <summary>Details</summary>
              <dl className="facts">
                {!agent.custom && <div><dt>Found by</dt><dd title={agent.detectedBy ?? ""}>{agent.detectedBy ?? "Marked as installed by you"}</dd></div>}
                <div><dt>Directory</dt><dd>{agent.usesGlobalDirectory ? "Global" : agent.manualPath && agent.manualPath !== agent.nativePath ? "Custom" : "Agent's own folder"}</dd></div>
                {agent.connected && <div><dt>Skills appear as</dt><dd>{agent.linkStyle === "link" ? "Folder links" : agent.copiedSkills > 0 ? "Real files, copied" : "Real files, stored once"}</dd></div>}
              </dl>
              <div className="path">{agent.skillPath || "Not configured"}</div>
              {agent.connected && agent.copiedSkills > 0 && <p className="warning-text">The library's drive doesn't support hard links, so {agent.copiedSkills} {agent.copiedSkills === 1 ? "skill is a copy" : "skills are copies"} here and take their space twice. Folder links avoid that.</p>}
            </details>
          </article>
        ))}
      </div>
      {otherAgents.length > 0 && (
        <details className="fold others">
          <summary>Not installed <b>{otherAgents.length}</b></summary>
          <div className="rows">
            {otherAgents.map((agent) => (
              <div className="row" key={agent.id} title={undetectedReason(agent)}>
                <AgentLogo agent={agent} />
                <span className="row-text"><strong>{agent.name}</strong></span>
                {agent.custom
                  ? <button type="button" className="link-button danger" onClick={() => removeAgent(agent)} disabled={busy}>Remove agent</button>
                  : agent.presence === "hidden"
                    ? <button type="button" className="link-button" onClick={() => setAgentPresence(agent, null)}>Detect automatically</button>
                    : <button type="button" className="link-button" onClick={() => setAgentPresence(agent, "shown")}>Mark as installed</button>}
              </div>
            ))}
          </div>
        </details>
      )}
    </>
  );
}
