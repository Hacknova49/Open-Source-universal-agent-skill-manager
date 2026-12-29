import { Search, X } from "lucide-react";
import type { ViewProps } from "../../hooks/useUasm";
import { Overlay } from "../ui/Dialog";
import { Alert, SkillDot } from "../ui/controls";

export function LauncherDialog({ app, state }: ViewProps) {
  const {
    activeAgent,
    activeSkillIds,
    busy,
    copyInvocationPrompt,
    detectedAgents,
    error,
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
  const close = () => setLauncherOpen(false);
  const shown = state.skills.filter((skill) => `${skill.name} ${skill.description} ${skill.category}`.toLowerCase().includes(launcherQuery.toLowerCase()));

  return (
    <Overlay spotlight label="UASM skill launcher" onClose={close}>
      <div className="spotlight-search">
        <Search aria-hidden />
        <input autoFocus aria-label="Search skills" value={launcherQuery} onChange={(event) => setLauncherQuery(event.target.value)} placeholder="Choose a skill" />
        <button type="button" className="icon-button" onClick={close} aria-label="Close launcher"><X aria-hidden /></button>
      </div>
      {error && <div className="group"><Alert>{error}</Alert></div>}
      <div className="spotlight-results">
        {shown.map((skill) => (
          <button type="button" className={launcherSkillId === skill.id ? "spotlight-item selected" : "spotlight-item"} aria-pressed={launcherSkillId === skill.id} key={skill.id} onClick={() => setLauncherSkillId(skill.id)}>
            <SkillDot active={activeSkillIds.has(skill.id)} />
            <span><strong>{skill.name}</strong><small>{skill.description}</small></span>
          </button>
        ))}
        {shown.length === 0 && <div className="empty">{state.skills.length === 0 ? <><strong>No skills available</strong><p>Import a skill first.</p></> : <strong>Nothing found</strong>}</div>}
      </div>
      <div className="spotlight-foot">
        <label>
          Agent
          <select value={launcherAgentId} onChange={(event) => setLauncherAgentId(event.target.value)}>
            <option value="">Select an agent...</option>
            {detectedAgents.map((agent) => <option key={agent.id} value={agent.id}>{agent.name}</option>)}
          </select>
        </label>
        <button type="button" className="primary" onClick={copyInvocationPrompt} disabled={!launcherSkillId || !launcherAgentId || Boolean(busy)}>Copy prompt</button>
        <p title={activeAgent?.project ?? undefined}>
          {activeAgent && `Active: ${activeAgent.application}${detectedAgents.some((agent) => agent.id === activeAgent.agentId) ? ` · Detected ${activeAgent.agentName}` : " · Agent not identified"}. `}
          Paste the copied prompt into your agent.
        </p>
      </div>
    </Overlay>
  );
}
