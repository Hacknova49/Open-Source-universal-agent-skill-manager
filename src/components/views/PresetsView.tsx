import { Link2 } from "lucide-react";
import type { ViewProps } from "../../hooks/useUasm";
import { AgentLogo } from "../ui/AgentLogo";
import { Menu } from "../ui/Menu";
import { Monogram } from "../ui/controls";

export function PresetsView({ app, state }: ViewProps) {
  const { applyPreset, capabilities, connectedAgents, deletePreset, presets, setPresetDraft, setView } = app;
  const busy = Boolean(app.busy);
  const name = (id: string) => state.skills.find((skill) => skill.id === id)?.name;

  return (
    <>
      {connectedAgents.length === 0 && (
        <div className="notice">
          <Link2 aria-hidden />
          <span>Connect an agent to use presets.</span>
          <button type="button" className="secondary" onClick={() => setView("agents")}>Open Agents</button>
        </div>
      )}
      {presets.length === 0 ? (
        <div className="empty large"><strong>No presets yet</strong><p>Group skills, then turn them on for an agent with one click.</p></div>
      ) : (
        <div className="cards">
          {presets.map((preset) => {
            const total = preset.skillIds.length;
            return (
              <article className="card" key={preset.id}>
                <div className="card-head">
                  <Monogram name={preset.name} />
                  <span className="card-title"><h3>{preset.name}</h3><small>{total} {total === 1 ? "skill" : "skills"}</small></span>
                  <Menu
                    label={`More actions for ${preset.name}`}
                    items={[
                      { label: "Edit preset...", run: () => setPresetDraft({ id: preset.id, name: preset.name, skillIds: preset.skillIds }) },
                      { label: "Delete preset...", danger: true, run: () => deletePreset(preset) },
                    ]}
                  />
                </div>
                <p className="clamp">{preset.skillIds.map(name).filter(Boolean).join(", ") || "No skills in the library"}</p>
                {connectedAgents.length > 0 && (
                  <div className="preset-agents">
                    {connectedAgents.map((agent) => {
                      const on = capabilities.filter((entry) => entry.agentId === agent.id && entry.status === "enabled" && preset.skillIds.includes(entry.skillId)).length;
                      return (
                        <div className="row" key={agent.id}>
                          <AgentLogo agent={agent} />
                          <span className="row-text"><strong>{agent.name}</strong><small>{on} of {total} on</small></span>
                          {on < total && <button type="button" className="link-button" aria-label={`Turn on ${preset.name} for ${agent.name}`} disabled={busy} onClick={() => applyPreset(preset, [agent], "add")}>Turn on</button>}
                          {on > 0 && on === total && <button type="button" className="link-button" aria-label={`Turn off ${preset.name} for ${agent.name}`} disabled={busy} onClick={() => applyPreset(preset, [agent], "remove")}>Turn off</button>}
                          <Menu
                            label={`More for ${preset.name} on ${agent.name}`}
                            disabled={busy || total === 0}
                            items={[
                              { label: "Use only this preset", run: () => applyPreset(preset, [agent], "only") },
                              on > 0 && on < total && { label: "Turn off", run: () => applyPreset(preset, [agent], "remove") },
                            ]}
                          />
                        </div>
                      );
                    })}
                  </div>
                )}
                {connectedAgents.length > 1 && <div className="card-actions"><button type="button" className="secondary grow" disabled={busy || total === 0} onClick={() => applyPreset(preset, connectedAgents, "add")}>Turn on for all agents</button></div>}
              </article>
            );
          })}
        </div>
      )}
    </>
  );
}
