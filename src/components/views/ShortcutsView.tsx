import { useState } from "react";
import { groupTarget } from "../../hooks/useShortcuts";
import type { ViewProps } from "../../hooks/useUasm";
import { agentOptions, shareActive } from "../../utils/agents";
import { Hint } from "../ui/Hint";
import { ShortcutInput } from "../ui/ShortcutInput";
import { Alert, SearchField, StateDot, Switch } from "../ui/controls";

export function ShortcutsView({ app, state }: ViewProps) {
  const {
    activeSkillIds,
    defaultAgentDraft,
    deleteSkillShortcut,
    groups,
    launcherShortcutDraft,
    openLauncher,
    saveDefaultAgent,
    saveLauncherShortcut,
    saveSkillAgentTarget,
    saveSkillShortcut,
    setLauncherShortcutDraft,
    setShortcutDrafts,
    setShortcutTarget,
    setShortcutTyping,
    setStartAtLogin,
    shortcutDrafts,
    shortcutSettings,
    shortcutTarget,
    startAtLogin,
  } = app;
  const [filter, setFilter] = useState("");
  const typing = shortcutSettings?.typesCommands ?? false;

  const targets = [
    ...groups.map((group) => ({ id: groupTarget(group), name: group.name, kind: "Group", state: shareActive(group.skillIds, activeSkillIds) })),
    ...state.skills.map((skill) => ({ id: skill.id, name: skill.name, kind: "Skill", state: shareActive([skill.id], activeSkillIds) })),
  ].map((target) => ({ ...target, binding: shortcutSettings?.skillShortcuts.find((item) => item.skillId === target.id) }));
  const query = filter.trim().toLowerCase();
  // Without a search, only what has a shortcut or is being edited.
  const shown = targets.filter((target) => query ? target.name.toLowerCase().includes(query) : target.binding || target.id === shortcutTarget);

  return (
    <div className="stack narrow">
      <section className="panel">
        <div className="panel-heading"><h2>In your agent's chat</h2><Hint label="shortcuts in a chat">Click into the chat and press the shortcut of a skill. UASM types its command, such as /code-review, and a group types the commands of all its skills. Only skills that are active in that agent are typed. Enter is never pressed, so you can still add your request.</Hint></div>
        <div className="rows">
          {shortcutSettings && !shortcutSettings.typingSupported ? <p className="row value">Typing into other apps only works on Windows. Shortcuts open the launcher here.</p> : (
            <label className="row">
              <span className="row-text"><strong>Type the command into the chat</strong><small>{typing ? "Shortcuts type into the app you are in." : "Shortcuts open the launcher with the skill."}</small></span>
              <Switch label="Type the command into the chat" checked={typing} onChange={setShortcutTyping} />
            </label>
          )}
          <div className="row wrap">
            <span className="row-text"><strong>Default agent</strong><small>Used when UASM cannot tell which agent you are in, for example in a browser.</small></span>
            <select aria-label="Default target agent" value={defaultAgentDraft} onChange={(event) => saveDefaultAgent(event.target.value)}>
              {agentOptions(state.agents, defaultAgentDraft).map((agent) => <option key={agent.id} value={agent.id}>{agent.name}{agent.detected ? "" : " (not installed)"}</option>)}
            </select>
          </div>
          <label className="row">
            <span className="row-text"><strong>Run in the background from sign-in</strong><small>{startAtLogin === null ? "Available in the installed version. " : ""}Shortcuts work while UASM runs. Closing its window keeps it in the tray.</small></span>
            {startAtLogin !== null && <Switch label="Run in the background from sign-in" checked={startAtLogin} onChange={setStartAtLogin} />}
          </label>
        </div>
      </section>
      <section className="panel">
        <div className="panel-heading"><h2>Skills and groups</h2></div>
        <div className="group"><SearchField aria-label="Find a skill or group" placeholder="Find a skill or group to give it a shortcut" value={filter} onChange={(event) => setFilter(event.target.value)} /></div>
        <div className="rows">
          {shown.length === 0 && <div className="empty"><strong>{query ? "Nothing found" : "No shortcuts yet"}</strong>{!query && <p>Search for a skill or group above.</p>}</div>}
          {shown.map(({ id, name, kind, state: active, binding }) => {
            const agent = state.agents.find((item) => item.id === shortcutSettings?.skillAgentTargets[id]);
            const open = shortcutTarget === id;
            return (
              <div key={id}>
                <button type="button" className="row" aria-expanded={open} aria-label={`Shortcut for ${name}`} onClick={() => setShortcutTarget(open ? "" : id)}>
                  <StateDot state={active} />
                  <span className="row-text"><strong>{name}</strong>{kind === "Group" && <small>Group</small>}</span>
                  {agent && <span className="value">{agent.name}</span>}
                  {binding && !binding.registered && <span className="tag risk-medium">Not working</span>}
                  {binding ? <kbd>{binding.accelerator}</kbd> : <span className="value reveal">Set up</span>}
                </button>
                {open && (
                  <div className="row wrap row-editor">
                    {kind === "Skill" && (
                      <select aria-label={`Target agent for ${name}`} value={shortcutSettings?.skillAgentTargets[id] ?? ""} onChange={(event) => saveSkillAgentTarget(id, event.target.value)}>
                        <option value="">Default agent</option>
                        {agentOptions(state.agents, shortcutSettings?.skillAgentTargets[id]).map((item) => <option key={item.id} value={item.id}>{item.name}{item.detected ? "" : " (not installed)"}</option>)}
                      </select>
                    )}
                    <ShortcutInput label={`Keys for ${name}`} placeholder="Press Ctrl+Alt+K" value={shortcutDrafts[id] ?? ""} onChange={(value) => setShortcutDrafts((current) => ({ ...current, [id]: value }))} onSave={() => saveSkillShortcut(id)} />
                    <button type="button" className="secondary" onClick={() => saveSkillShortcut(id)}>{binding ? "Update" : "Assign"}</button>
                    {binding && <button type="button" className="link-button danger" aria-label={`Remove the shortcut for ${name}`} onClick={() => deleteSkillShortcut(id)}>Remove</button>}
                  </div>
                )}
              </div>
            );
          })}
        </div>
      </section>
      <section className="panel">
        <div className="panel-heading"><h2>Skill picker</h2><Hint label="the skill picker">Press it in any chat, type part of a name, and press Enter. UASM types the command of that skill or group. In UASM itself, or when typing is off, it opens the launcher, which copies a prompt.</Hint><button type="button" className="link-button" onClick={() => openLauncher()}>Open launcher</button></div>
        <div className="rows">
          {shortcutSettings && !shortcutSettings.launcherRegistered && <div className="group"><Alert>This shortcut is not working. Another app may use it; choose a different one.</Alert></div>}
          <div className="row wrap">
            <span className="row-text"><strong>Keyboard shortcut</strong></span>
            <ShortcutInput label="Global launcher keyboard shortcut" placeholder="Ctrl+Shift+Space" value={launcherShortcutDraft} onChange={setLauncherShortcutDraft} onSave={saveLauncherShortcut} />
            <button type="button" className="secondary" aria-label="Save shortcut" onClick={saveLauncherShortcut}>Save</button>
          </div>
        </div>
      </section>
    </div>
  );
}
