import { useState } from "react";
import "../../styles/health.css";
import type { AppState, Skill } from "../../types";
import type { SkillOverlap } from "../../types/health";
import type { useHealth } from "../../hooks/useHealth";
import type { Uasm } from "../../hooks/useUasm";

type Props = { part: ReturnType<typeof useHealth>; app: Uasm; state: AppState };

const HEAVIEST = 10;
const SHOWN = 25;

/** Token counts are estimates, so they always carry a "~". */
const tokens = (count: number) => `~${count >= 1000 ? `${(count / 1000).toFixed(1)}k` : count}`;
const size = (bytes: number) => bytes < 1024 ? `${bytes} B` : bytes < 1048576 ? `${(bytes / 1024).toFixed(1)} KB` : `${(bytes / 1048576).toFixed(1)} MB`;
const count = (amount: number, word: string) => `${amount} ${word}${amount === 1 ? "" : "s"}`;
const gradeRisk = { A: "low", B: "low", C: "medium", D: "medium", F: "high" };

const OVERLAPS: Record<SkillOverlap["kind"], { title: string; detail: string }> = {
  content: { title: "Same files", detail: "These folders hold exactly the same skill. Keep one." },
  name: { title: "Same name", detail: "Agents cannot tell these skills apart by name. Compare them, then rename or remove one." },
  similar: { title: "Maybe the same job", detail: "An agent may pick either one. Compare them before you remove anything." },
};

export function HealthView({ part, app, state }: Props) {
  const { busy, connectedAgents, removeSkill, setGlobalSkill, setView } = app;
  const { openEditor, report, startNewSkill } = part;
  const [agentId, setAgentId] = useState("");
  const [filter, setFilter] = useState("");
  const [showAll, setShowAll] = useState(false);
  const find = (id: string) => state.skills.find((skill) => skill.id === id);

  const agent = connectedAgents.find((item) => item.id === agentId) ?? connectedAgents[0];
  const heaviest = agent && report
    ? report.skills
      .filter((item) => item.agentIds.includes(agent.id))
      .sort((left, right) => right.residentTokens - left.residentTokens)
      .slice(0, HEAVIEST)
    : [];
  const query = filter.trim().toLowerCase();
  const matching = (report?.skills ?? [])
    .filter((item) => item.skillName.toLowerCase().includes(query))
    .sort((left, right) => left.score - right.score);
  const listed = showAll ? matching : matching.slice(0, SHOWN);

  return (
    <>
      <div className="health-toolbar">
        <p>These checks run on this computer. Nothing is sent anywhere.</p>
        <button className="primary" disabled={Boolean(busy)} onClick={startNewSkill}>+ New skill</button>
      </div>

      {!report ? (
        <div className="empty large"><strong>Checking your skills...</strong></div>
      ) : report.skills.length === 0 ? (
        <div className="empty large"><strong>No skills yet</strong><p>Create your first skill, or import one from Skills or Sources.</p></div>
      ) : (
        <div className="health-sections">
          <section className="panel">
            <div className="panel-heading"><h2>Context cost</h2></div>
            <div className="settings-body">
              <p>An agent reads the name and description of every skill that is turned on with each message, even if it never uses the skill. It reads the instructions only when it uses the skill. All numbers are estimates.</p>
              {!agent ? (
                <div className="global-directory-notice calm health-notice">
                  <span>No agent is connected to the global directory yet, so there is no cost to show per agent.</span>
                  <button className="secondary" onClick={() => setView("agents")}>Open Agents</button>
                </div>
              ) : (
                <>
                  <div className="health-agents">
                    {report.agents.map((cost) => (
                      <button key={cost.agentId} className={cost.agentId === agent.id ? "health-agent active" : "health-agent"} aria-pressed={cost.agentId === agent.id} onClick={() => setAgentId(cost.agentId)}>
                        <span>{cost.agentName}</span>
                        <strong>{tokens(cost.residentTokens)} tokens</strong>
                        <small>with each message, from {count(cost.skills, "skill")}</small>
                        <small>{tokens(cost.bodyTokens)} in all instructions</small>
                      </button>
                    ))}
                  </div>
                  {heaviest.length === 0 ? <p>No skill is turned on for {agent.name}.</p> : (
                    <div>
                      <h3 className="health-subheading">Heaviest for {agent.name}</h3>
                      {heaviest.map((item) => {
                        const skill = find(item.skillId);
                        return (
                          <div className="health-row" key={item.skillId}>
                            <span className="health-name"><strong>{item.skillName}</strong><small>{tokens(item.residentTokens)} tokens with each message, {tokens(item.bodyTokens)} when used</small></span>
                            {skill && <button className="text-button directory-option" aria-label={`Turn off ${item.skillName} for ${agent.name}`} disabled={Boolean(busy)} onClick={() => setGlobalSkill(skill, agent, false)}>Turn off for {agent.name}</button>}
                          </div>
                        );
                      })}
                      <p>A skill that is turned off stays in the library. Turn it on again in Capabilities.</p>
                    </div>
                  )}
                </>
              )}
            </div>
          </section>

          <section className="panel">
            <div className="panel-heading"><h2>Duplicates and overlap</h2></div>
            <div className="settings-body">
              {report.overlaps.length === 0 ? <p>No skills repeat each other.</p> : report.overlaps.map((overlap) => (
                <article className="staged-item" key={`${overlap.kind}-${overlap.skillIds.join("-")}`}>
                  <div className="staged-heading"><strong>{OVERLAPS[overlap.kind].title}</strong></div>
                  <p>{OVERLAPS[overlap.kind].detail}</p>
                  {overlap.sharedWords.length > 0 && <p>Both use these words: {overlap.sharedWords.join(", ")}.</p>}
                  {overlap.skillIds.map(find).filter((skill): skill is Skill => skill !== undefined).map((skill) => (
                    <div className="health-row" key={skill.id}>
                      <span className="health-name"><strong>{skill.name}</strong><small>{skill.path}</small></span>
                      <button className="text-button directory-option" aria-label={`Open ${skill.name} at ${skill.path}`} disabled={Boolean(busy)} onClick={() => openEditor(skill.id, skill.name)}>Open</button>
                      <button className="text-button" aria-label={`Remove ${skill.name} at ${skill.path}`} disabled={Boolean(busy)} onClick={() => removeSkill(skill)}>Remove</button>
                    </div>
                  ))}
                </article>
              ))}
            </div>
          </section>

          <section className="panel">
            <div className="panel-heading"><h2>Quality</h2></div>
            <div className="settings-body">
              <p>The score checks how SKILL.md is written. It does not prove that the skill works.</p>
              <input className="health-filter" aria-label="Filter skills" placeholder="Filter skills..." value={filter} onChange={(event) => setFilter(event.target.value)} />
              <div>
                {listed.map((item) => (
                  <div className="health-row" key={item.skillId}>
                    <span className={`tag health-grade risk-${gradeRisk[item.grade]}`}>{item.grade} · {item.score}</span>
                    <div className="health-name">
                      <strong>{item.skillName}</strong>
                      {item.advice.length === 0 ? <small>Nothing to improve</small> : (
                        <details>
                          <summary aria-label={`Advice for ${item.skillName}`}>{count(item.advice.length, "thing")} to improve</summary>
                          <ul>{item.advice.map((advice) => <li key={advice.text}>{advice.text} <small>(-{advice.points})</small></li>)}</ul>
                        </details>
                      )}
                    </div>
                    <button className="text-button directory-option" aria-label={`Edit ${item.skillName}`} disabled={Boolean(busy)} onClick={() => openEditor(item.skillId, item.skillName)}>Edit</button>
                  </div>
                ))}
                {matching.length === 0 && <p>No skill matches.</p>}
              </div>
              {matching.length > listed.length && <button className="secondary" onClick={() => setShowAll(true)}>Show all {matching.length} skills</button>}
            </div>
          </section>
        </div>
      )}

      <NewSkillDialog part={part} busy={busy} categories={state.skills.map((skill) => skill.category)} />
      <EditorDialog part={part} busy={busy} />
    </>
  );
}

function NewSkillDialog({ part, busy, categories }: { part: Props["part"]; busy: string; categories: string[] }) {
  const { cancelNewSkill, createSkill, dialogError, newSkill, setNewSkill } = part;
  if (!newSkill) return null;

  const set = (change: Partial<typeof newSkill>) => setNewSkill({ ...newSkill, ...change });
  const complete = newSkill.name.trim() && newSkill.description.trim() && newSkill.whenToUse.trim();

  return (
    <div className="overlay" role="presentation">
      <section className="dialog wide-dialog" role="dialog" aria-modal="true" aria-label="New skill">
        <div className="dialog-head"><div><p className="eyebrow">NEW SKILL</p><h2>Create a skill</h2></div><button onClick={cancelNewSkill} aria-label="Close new skill">×</button></div>
        <form className="health-form" onSubmit={(event) => { event.preventDefault(); createSkill(); }}>
          <label>Name<input autoFocus maxLength={64} placeholder="release-notes" value={newSkill.name} onChange={(event) => set({ name: event.target.value })} /><small>Saved in lower case, with hyphens instead of spaces.</small></label>
          <label>What does it do?<textarea rows={2} maxLength={900} placeholder="Writes release notes from the git history." value={newSkill.description} onChange={(event) => set({ description: event.target.value })} /></label>
          <label>Use when...<textarea rows={2} maxLength={900} placeholder="the user asks for release notes or a changelog" value={newSkill.whenToUse} onChange={(event) => set({ whenToUse: event.target.value })} /><small>Agents choose a skill by these two texts.</small></label>
          <label>Instructions (optional)<textarea className="health-code" rows={8} spellCheck={false} placeholder={"## Steps\n\n1. ..."} value={newSkill.instructions} onChange={(event) => set({ instructions: event.target.value })} /></label>
          <label>Category (optional)<input maxLength={48} list="health-categories" value={newSkill.category} onChange={(event) => set({ category: event.target.value })} /></label>
          <datalist id="health-categories">{[...new Set(categories)].sort().map((category) => <option key={category} value={category} />)}</datalist>
          {dialogError && <div className="alert health-alert" role="alert">{dialogError}</div>}
          <div className="dialog-actions">
            <button type="button" className="secondary" onClick={cancelNewSkill}>Cancel</button>
            <button type="submit" className="primary" disabled={Boolean(busy) || !complete}>Create skill</button>
          </div>
        </form>
      </section>
    </div>
  );
}

function EditorDialog({ part, busy }: { part: Props["part"]; busy: string }) {
  const { closeEditor, dialogError, draft, reloadEditor, saveEditor, setDraft, skillDocument, unsaved } = part;
  if (!skillDocument) return null;

  return (
    <div className="overlay" role="presentation">
      <section className="dialog document-dialog" role="dialog" aria-modal="true" aria-label={`Edit ${skillDocument.skillName}`}>
        <div className="dialog-head"><div><p className="eyebrow">SKILL.MD</p><h2>{skillDocument.skillName}</h2></div><button onClick={closeEditor} aria-label="Close editor">×</button></div>
        <textarea
          className="health-code health-editor"
          aria-label="SKILL.md text"
          spellCheck={false}
          readOnly={Boolean(busy)}
          value={draft}
          onChange={(event) => setDraft(event.target.value)}
          onKeyDown={(event) => {
            if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "s") {
              event.preventDefault();
              if (!busy) saveEditor();
            }
          }}
        />
        {skillDocument.files.length > 0 && (
          <details className="health-files">
            <summary>{count(skillDocument.files.length, "other file")} in this skill</summary>
            <ul>{skillDocument.files.map((file) => <li key={file.name}>{file.name} <small>{size(file.bytes)}</small></li>)}</ul>
          </details>
        )}
        {dialogError && <div className="alert health-alert" role="alert">{dialogError}</div>}
        <div className="dialog-actions health-actions">
          <span role="status">{unsaved ? "Unsaved changes" : "No unsaved changes"}</span>
          <button className="secondary" disabled={Boolean(busy)} onClick={reloadEditor}>Load again from disk</button>
          <button className="secondary" onClick={closeEditor}>Close</button>
          <button className="primary" disabled={Boolean(busy) || !unsaved || !draft.trim()} onClick={saveEditor}>Save</button>
        </div>
      </section>
    </div>
  );
}
