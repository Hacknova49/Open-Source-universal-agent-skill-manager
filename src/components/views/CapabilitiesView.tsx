import type { ViewProps } from "../../hooks/useUasm";

export function CapabilitiesView({ app, state }: ViewProps) {
  const { capabilities, capabilityAgents, setGlobalSkill, uninstallSkill } = app;

  return (
    <section className="panel capability-panel">
      <div className="panel-heading"><h2>Skill availability by agent</h2></div>
      <p className="security-intro">For agents connected to the global directory, Enabled means the skill appears in the agent's own folder without a copy, and you can turn it off for that agent. For other agents: Global means the agent is set to the global skill directory, which most agents do not search by themselves; Enabled means UASM manages a working integration; Installed means a skill folder exists but is not managed by UASM; Available means it exists only in central storage; Broken means a managed destination is missing. Runtime access is not verified.</p>
      {state.skills.length === 0 ? <div className="empty"><strong>No central skills</strong><p>Import skills to compare agent availability.</p></div> : (
        <div className="table-scroll">
          <table className="capability-table">
            <thead><tr><th>Skill</th>{capabilityAgents.map((agent) => <th key={agent.id}>{agent.name}</th>)}</tr></thead>
            <tbody>{state.skills.map((skill) => (
              <tr key={skill.id}>
                <td><strong>{skill.name}</strong><small>{skill.category}</small></td>
                {capabilityAgents.map((agent) => {
                  const entry = capabilities.find((item) => item.skillId === skill.id && item.agentId === agent.id);
                  return <td key={agent.id}>
                    <span className={`tag capability-${entry?.status ?? "available"}`} title={entry?.detail}>{entry?.status ?? "available"}</span>
                    {entry?.managed && <button className="text-button" onClick={() => uninstallSkill(skill, agent)}>Remove</button>}
                    {entry?.connected && <button className="text-button directory-option" aria-label={`${entry.status === "enabled" ? "Turn off" : "Turn on"} ${skill.name} for ${agent.name}`} onClick={() => setGlobalSkill(skill, agent, entry.status !== "enabled")}>{entry.status === "enabled" ? "Turn off" : "Turn on"}</button>}
                  </td>;
                })}
              </tr>
            ))}</tbody>
          </table>
        </div>
      )}
    </section>
  );
}
