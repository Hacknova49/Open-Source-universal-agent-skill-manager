import { Link2 } from "lucide-react";
import { groupTarget } from "../../hooks/useShortcuts";
import type { SetKind } from "../../hooks/useLibraryTools";
import type { ViewProps } from "../../hooks/useUasm";
import { shareActive } from "../../utils/agents";
import { AgentLogo } from "../ui/AgentLogo";
import { Menu } from "../ui/Menu";
import { Monogram, StateDot } from "../ui/controls";

const TEXTS = {
  preset: { connect: "Connect an agent to use presets.", empty: "No presets yet", hint: "Group skills, then turn them on for an agent with one click." },
  group: { connect: "Connect an agent to turn groups on and off.", empty: "No groups yet", hint: "Name a group while you install skills, or select skills in the Skill Explorer and choose Add to group." },
};

export function PresetsView(props: ViewProps) {
  return <SkillSets {...props} kind="preset" />;
}

export function GroupsView(props: ViewProps) {
  return <SkillSets {...props} kind="group" />;
}

/** The cards of all presets, or of all groups. */
function SkillSets({ app, state, kind }: ViewProps & { kind: SetKind }) {
  const { activeSkillIds, applyPreset, capabilities, connectedAgents, copyShareCode, deletePreset, deleteSkillShortcut, editShortcut, exportSkills, openSync, shortcutSettings, setPresetDraft, setView } = app;
  const presets = kind === "group" ? app.groups : app.presets;
  const texts = TEXTS[kind];
  const busy = Boolean(app.busy);
  const name = (id: string) => state.skills.find((skill) => skill.id === id)?.name;

  return (
    <>
      {connectedAgents.length === 0 && (
        <div className="notice">
          <Link2 aria-hidden />
          <span>{texts.connect}</span>
          <button type="button" className="secondary" onClick={() => setView("agents")}>Open Agents</button>
        </div>
      )}
      {presets.length === 0 ? (
        <div className="empty large"><strong>{texts.empty}</strong><p>{texts.hint}</p></div>
      ) : (
        <div className="cards">
          {presets.map((preset) => {
            const total = preset.skillIds.length;
            const shortcut = kind === "group" ? shortcutSettings?.skillShortcuts.find((item) => item.skillId === groupTarget(preset)) : undefined;
            const countOn = (agentId: string) => capabilities.filter((entry) => entry.agentId === agentId && entry.status === "enabled" && preset.skillIds.includes(entry.skillId)).length;
            const anyOn = connectedAgents.some((agent) => countOn(agent.id) > 0);
            const allOn = connectedAgents.every((agent) => countOn(agent.id) === total);
            return (
              <article className="card" key={preset.id}>
                <div className="card-head">
                  {kind === "group" ? <StateDot state={shareActive(preset.skillIds, activeSkillIds)} /> : <Monogram name={preset.name} />}
                  <span className="card-title"><h3>{preset.name}</h3><small>{total} {total === 1 ? "skill" : "skills"}</small></span>
                  {shortcut && <kbd>{shortcut.accelerator}</kbd>}
                  <Menu
                    label={`More actions for ${preset.name}`}
                    items={[
                      { label: `Edit ${kind}...`, run: () => setPresetDraft({ kind, id: preset.id, name: preset.name, skillIds: preset.skillIds }) },
                      kind === "group" && { label: "Save as preset...", disabled: total === 0, run: () => setPresetDraft({ kind: "preset", id: null, name: preset.name, skillIds: preset.skillIds }) },
                      kind === "group" && { label: "Sync to agents...", disabled: total === 0, run: () => openSync(state.skills.filter((skill) => preset.skillIds.includes(skill.id))) },
                      kind === "group" && { label: "Copy share code", disabled: busy || total === 0, title: "For skills from GitHub", run: () => copyShareCode(preset) },
                      kind === "group" && { label: "Share as ZIP file...", disabled: busy || total === 0, run: () => exportSkills(state.skills.filter((skill) => preset.skillIds.includes(skill.id)), preset.name) },
                      kind === "group" && { label: "Set shortcut...", run: () => editShortcut(groupTarget(preset)) },
                      connectedAgents.length > 1 && { label: "Turn off for all agents", disabled: busy || !anyOn, run: () => applyPreset(preset, connectedAgents, "remove", kind) },
                      { label: `Delete ${kind}...`, danger: true, run: () => deletePreset(preset, kind, async () => { if (shortcut) await deleteSkillShortcut(shortcut.skillId); }) },
                    ]}
                  />
                </div>
                <p className="clamp">{preset.skillIds.map(name).filter(Boolean).join(", ") || "No skills in the library"}</p>
                {connectedAgents.length > 0 && (
                  <div className="preset-agents">
                    {connectedAgents.map((agent) => {
                      const on = countOn(agent.id);
                      return (
                        <div className="row" key={agent.id}>
                          <AgentLogo agent={agent} />
                          <span className="row-text"><strong>{agent.name}</strong><small>{on} of {total} on</small></span>
                          {on < total && <button type="button" className="link-button" aria-label={`Turn on ${preset.name} for ${agent.name}`} disabled={busy} onClick={() => applyPreset(preset, [agent], "add", kind)}>Turn on</button>}
                          {on > 0 && on === total && <button type="button" className="link-button" aria-label={`Turn off ${preset.name} for ${agent.name}`} disabled={busy} onClick={() => applyPreset(preset, [agent], "remove", kind)}>Turn off</button>}
                          <Menu
                            label={`More for ${preset.name} on ${agent.name}`}
                            disabled={busy || total === 0}
                            items={[
                              { label: `Use only this ${kind}`, run: () => applyPreset(preset, [agent], "only", kind) },
                              on > 0 && on < total && { label: "Turn off", run: () => applyPreset(preset, [agent], "remove", kind) },
                            ]}
                          />
                        </div>
                      );
                    })}
                  </div>
                )}
                {connectedAgents.length > 1 && <div className="card-actions"><button type="button" className="secondary grow" disabled={busy || total === 0} onClick={() => applyPreset(preset, connectedAgents, allOn ? "remove" : "add", kind)}>{allOn && total > 0 ? "Turn off for all agents" : "Turn on for all agents"}</button></div>}
              </article>
            );
          })}
        </div>
      )}
    </>
  );
}
