import { agentOptions } from "../../utils/agents";
import type { ViewProps } from "../../hooks/useUasm";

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

  return (
    <section className="panel shortcut-panel">
      <div className="panel-heading"><h2>Global skill launcher</h2></div>
      <div className="launcher-config">
        <p>Open the searchable skill launcher from anywhere with this keyboard shortcut. Choose a default agent, then override it for individual skills when needed.</p>
        {shortcutSettings && !shortcutSettings.launcherRegistered && <div className="alert inline">The global shortcut is not registered (it may conflict with another app). Use “Open launcher” here or choose another shortcut.</div>}
        <div className="shortcut-edit">
          <input
            aria-label="Global launcher keyboard shortcut"
            value={launcherShortcutDraft}
            onChange={(event) => setLauncherShortcutDraft(event.target.value)}
            placeholder="Ctrl+Shift+Space"
          />
          <button className="primary" onClick={saveLauncherShortcut}>Save shortcut</button>
          <button className="secondary" onClick={() => openLauncher()}>Open launcher</button>
        </div>
        <label className="default-agent-select">
          Default target agent
          <select value={defaultAgentDraft} onChange={(event) => saveDefaultAgent(event.target.value)}>
            {agentOptions(state.agents, defaultAgentDraft).map((agent) => <option key={agent.id} value={agent.id}>{agent.name}{agent.detected ? "" : " (not installed)"}</option>)}
          </select>
        </label>
      </div>
      <div className="panel-heading"><h2>Skill shortcuts and targets</h2></div>
      {state.skills.length === 0 ? (
        <div className="empty"><strong>No skills available</strong><p>Import a skill to assign it a shortcut.</p></div>
      ) : (
        <div className="shortcut-list">
          {state.skills.map((skill) => {
            const binding = shortcutSettings?.skillShortcuts.find((item) => item.skillId === skill.id);
            return (
              <div className="shortcut-row" key={skill.id}>
                <span className="skill-icon">{skill.name.charAt(0).toUpperCase()}</span>
                <span className="shortcut-skill"><strong>{skill.name}</strong><small>{skill.category}</small></span>
                <select
                  aria-label={`Target agent for ${skill.name}`}
                  value={shortcutSettings?.skillAgentTargets[skill.id] ?? ""}
                  onChange={(event) => saveSkillAgentTarget(skill.id, event.target.value)}
                >
                  <option value="">Default target</option>
                  {agentOptions(state.agents, shortcutSettings?.skillAgentTargets[skill.id]).map((agent) => <option key={agent.id} value={agent.id}>{agent.name}{agent.detected ? "" : " (not installed)"}</option>)}
                </select>
                {binding && <kbd>{binding.accelerator}</kbd>}
                {binding && !binding.registered && <span className="tag risk-medium">Not registered</span>}
                <input
                  aria-label={`Shortcut for ${skill.name}`}
                  value={shortcutDrafts[skill.id] ?? ""}
                  onChange={(event) => setShortcutDrafts((current) => ({ ...current, [skill.id]: event.target.value }))}
                  onKeyDown={(event) => { if (event.key === "Enter") saveSkillShortcut(skill.id); }}
                  placeholder="Ctrl+Alt+K"
                />
                <button className="secondary" onClick={() => saveSkillShortcut(skill.id)}>{binding ? "Update" : "Assign"}</button>
                {binding && <button className="text-button" onClick={() => deleteSkillShortcut(skill.id)}>Remove</button>}
              </div>
            );
          })}
        </div>
      )}
    </section>
  );
}
