import { formatBytes } from "../../utils/format";
import type { ViewProps } from "../../hooks/useUasm";
import type { GlobalSwitchAgent } from "../../types";

const ACTIONS: Record<string, string> = {
  add: "New",
  same: "Already in library",
  replace: "Replaces library copy",
  keep: "Stays with the agent",
};

function summary(agent: GlobalSwitchAgent) {
  if (agent.skills.length === 0) return "No skills in its folder yet";
  const count = (action: string) => agent.skills.filter((skill) => skill.action === action).length;
  const parts = [
    [count("add"), "new"],
    [count("replace"), "replace the library copy"],
    [count("same"), "already in the library"],
    [count("keep"), "cannot be copied"],
  ].filter(([number]) => number).map(([number, label]) => `${number} ${label}`);
  return `${agent.skills.length} ${agent.skills.length === 1 ? "skill" : "skills"} · ${parts.join(", ")}`;
}

/** Previews what connecting agents to the global directory does, and asks how. */
export function GlobalSwitchDialog({ app }: ViewProps) {
  const {
    busy,
    globalSwitch,
    globalSwitchOptions: options,
    runGlobalSwitch,
    setGlobalSwitch,
    setGlobalSwitchOptions,
  } = app;
  if (!globalSwitch) return null;

  const ready = globalSwitch.agents.filter((agent) => !agent.blocked);
  const originalBytes = ready.reduce((total, agent) => total + agent.bytes, 0);
  const close = () => setGlobalSwitch(null);
  const set = (change: Partial<typeof options>) => setGlobalSwitchOptions((current) => ({ ...current, ...change }));

  return (
    <div className="overlay" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) close(); }}>
      <section className="dialog wide-dialog" role="dialog" aria-modal="true" aria-label="Connect to the global directory">
        <div className="dialog-head"><div><p className="eyebrow">GLOBAL DIRECTORY</p><h2>Keep every skill in one place</h2></div><button onClick={close}>×</button></div>
        <p>Agents only search their own skill folder. UASM turns that folder into a link to the agent's folder inside your library, so each skill is stored once and every agent still finds it. New skills then reach connected agents automatically.</p>
        <div className="switch-agents">
          {globalSwitch.agents.map((agent) => (
            <details key={agent.agentId} className={agent.blocked ? "blocked" : ""}>
              <summary>
                <span><strong>{agent.agentName}</strong><small>{agent.blocked ? `Cannot be connected: ${agent.blocked}` : summary(agent)}</small></span>
              </summary>
              <div className="switch-paths" title={`${agent.ownPath} → ${agent.viewPath}`}>{agent.ownPath} <b>→</b> {agent.viewPath}</div>
              {agent.skills.map((skill) => (
                <div className="switch-skill" key={skill.folder}>
                  <span>{skill.name}</span>
                  <small>{formatBytes(skill.bytes)}</small>
                  <span className={`tag switch-${skill.action}`}>{ACTIONS[skill.action] ?? skill.action}</span>
                </div>
              ))}
              {agent.otherEntries > 0 && <p className="switch-note">{agent.otherEntries} other {agent.otherEntries === 1 ? "item stays" : "items stay"} in the agent's folder unchanged.</p>}
            </details>
          ))}
        </div>
        <div className="switch-options">
          <label>
            <input type="checkbox" checked={options.importSkills} onChange={(event) => set({ importSkills: event.target.checked })} />
            <span><strong>Copy the agents' current skills to the global directory</strong><small>A skill that is already there is replaced. The replaced version is kept in the library's Backups folder.</small></span>
          </label>
          <label>
            <input type="checkbox" checked={options.shareAll} onChange={(event) => set({ shareAll: event.target.checked })} />
            <span><strong>Share every skill with every connected agent</strong><small>Turn off to let each agent keep only the skills it has now. You can change single skills later in Capabilities.</small></span>
          </label>
          <label className={options.importSkills ? "" : "disabled"}>
            <input type="checkbox" checked={options.keepBackup || !options.importSkills} disabled={!options.importSkills} onChange={(event) => set({ keepBackup: event.target.checked })} />
            <span><strong>Keep a backup of the original folders{originalBytes > 0 ? ` (${formatBytes(originalBytes)})` : ""}</strong><small>{options.importSkills ? "Turn off to delete the original folders once every skill is safely in the library." : "The original folders are always kept when their skills are not copied."}</small></span>
          </label>
        </div>
        {globalSwitch.duplicateBytes > 0 && <p className="switch-note">{formatBytes(globalSwitch.duplicateBytes)} of these skills are copies of skills the library already has.</p>}
        <div className="dialog-actions">
          <button className="secondary" onClick={close}>Cancel</button>
          <button className="primary" onClick={runGlobalSwitch} disabled={busy !== "" || ready.length === 0}>
            Connect {ready.length} {ready.length === 1 ? "agent" : "agents"}
          </button>
        </div>
      </section>
    </div>
  );
}
