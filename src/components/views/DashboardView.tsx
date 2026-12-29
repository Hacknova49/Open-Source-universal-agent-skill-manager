import { ChevronRight, Link2, TriangleAlert } from "lucide-react";
import { formatBytes } from "../../utils/format";
import type { ViewProps } from "../../hooks/useUasm";
import type { Activity } from "../../types";
import { AgentLogo } from "../ui/AgentLogo";
import { Hint } from "../ui/Hint";
import { SkillDot } from "../ui/controls";

export function DashboardView({ app, state, activity }: ViewProps & { activity: Activity[] }) {
  const {
    activeSkillIds,
    agentsOnGlobalDirectory,
    busy,
    connectedAgents,
    detectedAgents,
    openGlobalSwitch,
    openLauncher,
    setView,
    unconnectedAgents,
    useOwnFolders,
  } = app;
  const names = (agents: typeof detectedAgents) => agents.map((agent) => agent.name).join(", ");

  return (
    <>
      {agentsOnGlobalDirectory.length > 0 && (
        <div className="notice warning">
          <TriangleAlert aria-hidden />
          <span><strong>{names(agentsOnGlobalDirectory)}</strong> may not find your skills.</span>
          <Hint label="this warning">UASM is set to use the global directory for these agents, but most agents only look in their own folder. Connect them, and their own folder leads to the global directory.</Hint>
          <button type="button" className="secondary" onClick={useOwnFolders} disabled={Boolean(busy)}>Use their own folders</button>
          <button type="button" className="primary" onClick={() => openGlobalSwitch(agentsOnGlobalDirectory)} disabled={Boolean(busy)}>Connect them</button>
        </div>
      )}
      {agentsOnGlobalDirectory.length === 0 && unconnectedAgents.length > 0 && (
        <div className="notice">
          <Link2 aria-hidden />
          <span><strong>{unconnectedAgents.length} {unconnectedAgents.length === 1 ? "agent is" : "agents are"} not connected</strong></span>
          <Hint label="connecting agents">Connects {names(unconnectedAgents)}. Their skills move into your library, duplicates are merged, and new skills reach them automatically.</Hint>
          <button type="button" className="primary" onClick={() => openGlobalSwitch(unconnectedAgents)} disabled={Boolean(busy)}>Connect to global directory</button>
        </div>
      )}
      <div className="metrics">
        <button type="button" onClick={() => setView("skills")}><strong>{state.skills.length}</strong><span>Skills</span></button>
        <button type="button" onClick={() => setView("agents")}><strong>{connectedAgents.length}<small> / {detectedAgents.length}</small></strong><span>Agents connected</span></button>
        <button type="button" onClick={() => setView("settings")}><strong>{formatBytes(state.storageSizeBytes)}</strong><span>Storage</span></button>
      </div>
      <div className="stack">
        <section className="panel">
          <div className="panel-heading"><h2>Agents</h2></div>
          {detectedAgents.length === 0 ? <div className="empty rows"><strong>No coding agents found</strong></div> : (
            <div className="agent-strip">
              {detectedAgents.map((agent) => (
                <button type="button" key={agent.id} title={agent.connected ? "Connected" : "Not connected"} onClick={() => setView("agents")}>
                  <AgentLogo agent={agent} />
                  <span>{agent.name}</span>
                  {agent.connected && <i className="status-dot" role="img" aria-label="Connected" />}
                </button>
              ))}
            </div>
          )}
        </section>
        <section className="panel">
          <div className="panel-heading"><h2>Recent skills</h2><button type="button" className="link-button" onClick={() => setView("skills")}>View all</button></div>
          <div className="rows">
            {state.skills.length === 0 && <div className="empty"><strong>No skills yet</strong><p>Import one to get started.</p></div>}
            {state.skills.slice(0, 5).map((skill) => (
              <button type="button" className="row" key={skill.id} title={skill.description} onClick={() => openLauncher(skill.id)}>
                <SkillDot active={activeSkillIds.has(skill.id)} />
                <span className="row-text"><strong>{skill.name}</strong></span>
                <ChevronRight className="chevron" aria-hidden />
              </button>
            ))}
          </div>
        </section>
        {activity.length > 0 && (
          <details className="fold">
            <summary>Recent activity</summary>
            <ul className="rows activity">
              {activity.map((item) => {
                const date = new Date(item.happenedAt * 1000);
                return <li className="row" key={item.id}><span>{item.detail}</span><time dateTime={date.toISOString()}>{date.toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" })}</time></li>;
              })}
            </ul>
          </details>
        )}
      </div>
    </>
  );
}
