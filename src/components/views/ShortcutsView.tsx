import { useState } from "react";
import { agentOptions } from "../../utils/agents";
import type { ViewProps } from "../../hooks/useUasm";
import { Hint } from "../ui/Hint";
import { Alert, Monogram } from "../ui/controls";

export function ShortcutsView({ app, state }: ViewProps) {
  const {
    defaultAgentDraft,
    deleteSkillShortcut,
    launcherShortcutDraft,
    openLauncher,
    saveDefaultAgent,
    saveLauncherShortcut,
    saveSkillAgentTarget,
    saveSkillShortcut,
    setLauncherShortcutDraft,
    setShortcutDrafts,
    shortcutDrafts,
    shortcutSettings,
  } = app;
  const [openId, setOpenId] = useState("");

  return (
    <div className="stack narrow">
      <section className="panel">
        <div className="panel-heading"><h2>Launcher</h2><Hint label="the launcher">Opens a searchable list of your skills from anywhere. The default agent is used unless you choose another one for a skill.</Hint><button type="button" className="link-button" onClick={() => openLauncher()}>Open launcher</button></div>
        <div className="rows">
          {shortcutSettings && !shortcutSettings.launcherRegistered && <div className="group"><Alert>This shortcut is not working. Another app may use it; choose a different one.</Alert></div>}
          <div className="row wrap">
            <span className="row-text"><strong>Keyboard shortcut</strong></span>
            <input
              aria-label="Global launcher keyboard shortcut"
              value={launcherShortcutDraft}
              onChange={(event) => setLauncherShortcutDraft(event.target.value)}
              onKeyDown={(event) => { if (event.key === "Enter") saveLauncherShortcut(); }}
              placeholder="Ctrl+Shift+Space"
            />
            <button type="button" className="secondary" aria-label="Save shortcut" onClick={saveLauncherShortcut}>Save</button>
          </div>
          <div className="row wrap">
            <span className="row-text"><strong>Default agent</strong></span>
            <select aria-label="Default target agent" value={defaultAgentDraft} onChange={(event) => saveDefaultAgent(event.target.value)}>
              {agentOptions(state.agents, defaultAgentDraft).map((agent) => <option key={agent.id} value={agent.id}>{agent.name}{agent.detected ? "" : " (not installed)"}</option>)}
            </select>
          </div>
        </div>
      </section>
      <section className="panel">
        <div className="panel-heading"><h2>Skills</h2></div>
        <div className="rows">
          {state.skills.length === 0 && <div className="empty"><strong>No skills yet</strong></div>}
          {state.skills.map((skill) => {
            const binding = shortcutSettings?.skillShortcuts.find((item) => item.skillId === skill.id);
            const target = state.agents.find((agent) => agent.id === shortcutSettings?.skillAgentTargets[skill.id]);
            const open = openId === skill.id;
            return (
              <div key={skill.id}>
                <button type="button" className="row" aria-expanded={open} aria-label={`Shortcut and agent for ${skill.name}`} onClick={() => setOpenId(open ? "" : skill.id)}>
                  <Monogram name={skill.name} />
                  <span className="row-text"><strong>{skill.name}</strong></span>
                  {target && <span className="value">{target.name}</span>}
                  {binding && !binding.registered && <span className="tag risk-medium">Not working</span>}
                  {binding ? <kbd>{binding.accelerator}</kbd> : <span className="value reveal">Set up</span>}
                </button>
                {open && (
                  <div className="row wrap row-editor">
                    <select
                      aria-label={`Target agent for ${skill.name}`}
                      value={shortcutSettings?.skillAgentTargets[skill.id] ?? ""}
                      onChange={(event) => saveSkillAgentTarget(skill.id, event.target.value)}
                    >
                      <option value="">Default agent</option>
                      {agentOptions(state.agents, shortcutSettings?.skillAgentTargets[skill.id]).map((agent) => <option key={agent.id} value={agent.id}>{agent.name}{agent.detected ? "" : " (not installed)"}</option>)}
                    </select>
                    <input
                      size={13}
                      aria-label={`Shortcut for ${skill.name}`}
                      value={shortcutDrafts[skill.id] ?? ""}
                      onChange={(event) => setShortcutDrafts((current) => ({ ...current, [skill.id]: event.target.value }))}
                      onKeyDown={(event) => { if (event.key === "Enter") saveSkillShortcut(skill.id); }}
                      placeholder="Ctrl+Alt+K"
                    />
                    <button type="button" className="secondary" onClick={() => saveSkillShortcut(skill.id)}>{binding ? "Update" : "Assign"}</button>
                    {binding && <button type="button" className="link-button danger" aria-label={`Remove the shortcut for ${skill.name}`} onClick={() => deleteSkillShortcut(skill.id)}>Remove</button>}
                  </div>
                )}
              </div>
            );
          })}
        </div>
      </section>
    </div>
  );
}
