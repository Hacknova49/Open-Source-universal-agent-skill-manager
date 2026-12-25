import type { ViewProps } from "../../hooks/useUasm";

export function LauncherDialog({ app, state }: ViewProps) {
  const {
    activeAgent,
    busy,
    copyInvocationPrompt,
    detectedAgents,
    launcherAgentId,
    launcherOpen,
    launcherQuery,
    launcherSkillId,
    setLauncherAgentId,
    setLauncherOpen,
    setLauncherQuery,
    setLauncherSkillId,
  } = app;
  if (!launcherOpen) return null;

  return (
    <div className="overlay launcher-overlay" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) setLauncherOpen(false); }}>
      <section className="dialog launcher-dialog" role="dialog" aria-modal="true" aria-label="UASM skill launcher">
        <div className="dialog-head">
          <div><p className="eyebrow">UASM SKILL LAUNCHER</p><h2>Choose a skill</h2></div>
          <button onClick={() => setLauncherOpen(false)} aria-label="Close launcher">×</button>
        </div>
        <input
          autoFocus
          className="launcher-search"
          value={launcherQuery}
          onChange={(event) => setLauncherQuery(event.target.value)}
          placeholder="Search skills..."
        />
        <div className="launcher-results">
          {state.skills
            .filter((skill) => `${skill.name} ${skill.description} ${skill.category}`.toLowerCase().includes(launcherQuery.toLowerCase()))
            .map((skill) => (
              <button
                className={launcherSkillId === skill.id ? "launcher-skill selected" : "launcher-skill"}
                key={skill.id}
                onClick={() => setLauncherSkillId(skill.id)}
              >
                <span className="skill-icon">{skill.name.charAt(0).toUpperCase()}</span>
                <span><strong>{skill.name}</strong><small>{skill.description}</small></span>
              </button>
            ))}
          {state.skills.length === 0 && <div className="empty"><strong>No skills available</strong><p>Import a skill first.</p></div>}
        </div>
        <div className="launcher-footer">
          {activeAgent && (
            <span className="active-agent-note" title={activeAgent.project ?? undefined}>
              Active: {activeAgent.application}
              {detectedAgents.some((agent) => agent.id === activeAgent.agentId) ? ` · Detected ${activeAgent.agentName}` : " · Agent not identified"}
            </span>
          )}
          <label htmlFor="launcher-agent">Target agent</label>
          <select id="launcher-agent" value={launcherAgentId} onChange={(event) => setLauncherAgentId(event.target.value)}>
            <option value="">Select an agent...</option>
            {detectedAgents.map((agent) => <option key={agent.id} value={agent.id}>{agent.name}</option>)}
          </select>
          <button className="primary" onClick={copyInvocationPrompt} disabled={!launcherSkillId || !launcherAgentId || Boolean(busy)}>
            Copy invocation prompt
          </button>
        </div>
        <p className="launcher-note">UASM prepares the prompt and copies it to your clipboard. Review and paste it into the target agent yourself.</p>
      </section>
    </div>
  );
}
