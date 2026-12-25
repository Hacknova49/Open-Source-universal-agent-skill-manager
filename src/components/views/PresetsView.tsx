import type { ViewProps } from "../../hooks/useUasm";

export function PresetsView({ app, state }: ViewProps) {
  const { applyPreset, busy, capabilities, connectedAgents, deletePreset, presets, setPresetDraft, setView } = app;
  const name = (id: string) => state.skills.find((skill) => skill.id === id)?.name;

  return (
    <>
      {connectedAgents.length === 0 && (
        <div className="global-directory-notice calm">
          <span>Presets switch skills for agents that are connected to the global directory. No agent is connected yet.</span>
          <button className="secondary" onClick={() => setView("agents")}>Open Agents</button>
        </div>
      )}
      {presets.length === 0 ? (
        <div className="empty large"><strong>No presets yet</strong><p>Group skills that belong together, then turn them on for an agent with one click. Nothing is copied.</p></div>
      ) : (
        <div className="agent-grid">
          {presets.map((preset) => {
            const total = preset.skillIds.length;
            return (
              <article className="agent-card preset-card" key={preset.id}>
                <div className="agent-card-head"><h3>{preset.name}</h3><span className="tag">{total} {total === 1 ? "skill" : "skills"}</span></div>
                <p>{preset.skillIds.map(name).filter(Boolean).join(", ") || "No skills in the library"}</p>
                {connectedAgents.map((agent) => {
                  const on = capabilities.filter((entry) => entry.agentId === agent.id && entry.status === "enabled" && preset.skillIds.includes(entry.skillId)).length;
                  return (
                    <div className="preset-agent" key={agent.id}>
                      <span>{agent.name}<small>{on} of {total} on</small></span>
                      {on < total && <button className="text-button directory-option" aria-label={`Turn on ${preset.name} for ${agent.name}`} disabled={Boolean(busy)} onClick={() => applyPreset(preset, [agent], "add")}>Turn on</button>}
                      {on > 0 && <button className="text-button directory-option" aria-label={`Turn off ${preset.name} for ${agent.name}`} disabled={Boolean(busy)} onClick={() => applyPreset(preset, [agent], "remove")}>Turn off</button>}
                      {total > 0 && <button className="text-button directory-option" aria-label={`Use only ${preset.name} for ${agent.name}`} disabled={Boolean(busy)} onClick={() => applyPreset(preset, [agent], "only")}>Use only this</button>}
                    </div>
                  );
                })}
                <div className="preset-actions">
                  {connectedAgents.length > 1 && <button className="secondary" disabled={Boolean(busy) || total === 0} onClick={() => applyPreset(preset, connectedAgents, "add")}>Turn on for all agents</button>}
                  <button className="text-button directory-option" onClick={() => setPresetDraft({ id: preset.id, name: preset.name, skillIds: preset.skillIds })}>Edit</button>
                  <button className="text-button" onClick={() => deletePreset(preset)}>Delete</button>
                </div>
              </article>
            );
          })}
        </div>
      )}
    </>
  );
}
