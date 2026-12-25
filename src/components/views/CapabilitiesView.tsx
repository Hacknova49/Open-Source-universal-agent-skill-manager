import type { ViewProps } from "../../hooks/useUasm";
import { AgentLogo } from "../ui/AgentLogo";
import { Hint } from "../ui/Hint";
import { Switch } from "../ui/controls";

export function CapabilitiesView({ app, state }: ViewProps) {
  const { capabilities, capabilityAgents, setGlobalSkill, uninstallSkill } = app;

  return (
    <section className="panel">
      <div className="panel-heading"><h2>Skills by agent</h2><Hint label="this table"><p>For agents connected to the global directory, a switch turns a skill on or off without copying it. Runtime access is not verified.</p><dl>
            <dt>Global</dt><dd>The agent is set to the global skill directory, which most agents do not search by themselves.</dd>
            <dt>Enabled</dt><dd>UASM manages a working integration.</dd>
            <dt>Installed</dt><dd>A skill folder exists but is not managed by UASM.</dd>
            <dt>Available</dt><dd>The skill exists only in central storage.</dd>
            <dt>Broken</dt><dd>A managed destination is missing.</dd>
          </dl></Hint></div>
      {state.skills.length === 0 ? <div className="empty rows"><strong>No central skills</strong><p>Import skills to compare agent availability.</p></div> : (
        <div className="table-scroll" tabIndex={0} role="region" aria-label="Skill availability by agent">
          <table className="capability-table">
            <thead><tr><th scope="col">Skill</th>{capabilityAgents.map((agent) => <th scope="col" key={agent.id}><span className="agent-head"><AgentLogo agent={agent} />{agent.name}</span></th>)}</tr></thead>
            <tbody>{state.skills.map((skill) => (
              <tr key={skill.id}>
                <td><strong>{skill.name}</strong></td>
                {capabilityAgents.map((agent) => {
                  const entry = capabilities.find((item) => item.skillId === skill.id && item.agentId === agent.id);
                  const status = entry?.status ?? "available";
                  const switchable = entry?.connected && (status === "enabled" || status === "available");
                  return (
                    <td key={agent.id}>
                      <div className="cell" title={entry?.detail}>
                        {!switchable && (status === "available" ? <span className="value" aria-label="Available">–</span> : <span className={`tag capability-${status}`}>{status}</span>)}
                        {entry?.managed && <button type="button" className="link-button danger" aria-label={`Remove ${skill.name} from ${agent.name}`} onClick={() => uninstallSkill(skill, agent)}>Remove</button>}
                        {entry?.connected && <Switch label={`${skill.name} for ${agent.name}`} checked={status === "enabled"} onChange={(enabled) => setGlobalSkill(skill, agent, enabled)} />}
                      </div>
                    </td>
                  );
                })}
              </tr>
            ))}</tbody>
          </table>
        </div>
      )}
    </section>
  );
}
