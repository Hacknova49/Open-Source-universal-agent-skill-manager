import { useState } from "react";
import { Plus } from "lucide-react";
import type { AppState, Skill } from "../../types";
import type { SkillOverlap } from "../../types/health";
import type { useHealth } from "../../hooks/useHealth";
import type { Uasm } from "../../hooks/useUasm";
import { AgentLogo } from "../ui/AgentLogo";
import { Dialog } from "../ui/Dialog";
import { Hint } from "../ui/Hint";
import { Alert, SearchField } from "../ui/controls";

type Props = { part: ReturnType<typeof useHealth>; app: Uasm; state: AppState };

const HEAVIEST = 5;
const SHOWN = 8;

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
      <div className="toolbar spread">
        <p>Checked on this computer only.</p>
        <button type="button" className="primary" disabled={Boolean(busy)} onClick={startNewSkill}><Plus aria-hidden />New skill</button>
      </div>

      {!report ? (
        <div className="empty large"><strong>Checking your skills...</strong></div>
      ) : report.skills.length === 0 ? (
        <div className="empty large"><strong>No skills yet</strong><p>Create your first skill, or import one from Skills or Sources.</p></div>
      ) : (
        <div className="stack">
          <section className="panel">
            <div className="panel-heading"><h2>Context cost</h2><Hint label="context cost">An agent reads the name and description of every skill that is turned on with each message, even if it never uses the skill. It reads the instructions only when it uses the skill. All numbers are estimates. A skill that is turned off stays in the library; turn it on again in Capabilities.</Hint></div>
            <div className="rows"><div className="group">
              {!agent ? (
                <div className="notice">
                  <span>Connect an agent to see its cost.</span>
                  <button type="button" className="secondary" onClick={() => setView("agents")}>Open Agents</button>
                </div>
              ) : (
                <>
                  <div className="health-agents">
                    {report.agents.map((cost) => (
                      <button type="button" key={cost.agentId} className="health-agent" title={`${count(cost.skills, "skill")}, ${tokens(cost.bodyTokens)} tokens in all instructions`} aria-pressed={cost.agentId === agent.id} onClick={() => setAgentId(cost.agentId)}>
                        <AgentLogo agent={{ id: cost.agentId, name: cost.agentName }} />
                        <span>{cost.agentName}</span>
                        <strong>{tokens(cost.residentTokens)} tokens</strong>
                        <small>per message</small>
                      </button>
                    ))}
                  </div>
                  {heaviest.length === 0 ? <p>No skill is turned on for {agent.name}.</p> : (
                    <div>
                      <h3>Heaviest skills</h3>
                      {heaviest.map((item) => {
                        const skill = find(item.skillId);
                        return (
                          <div className="row" key={item.skillId}>
                            <span className="row-text"><strong>{item.skillName}</strong></span>
                            <span className="value" title={`${tokens(item.bodyTokens)} tokens when used`}>{tokens(item.residentTokens)}</span>
                            {skill && <button type="button" className="link-button" aria-label={`Turn off ${item.skillName} for ${agent.name}`} disabled={Boolean(busy)} onClick={() => setGlobalSkill(skill, agent, false)}>Turn off</button>}
                          </div>
                        );
                      })}
                    </div>
                  )}
                </>
              )}
            </div></div>
          </section>

          <section className="panel">
            <div className="panel-heading"><h2>Duplicates and overlap</h2></div>
            <div className="rows"><div className="group">
              {report.overlaps.length === 0 ? <p>No skills repeat each other.</p> : report.overlaps.map((overlap) => (
                <article className="review" key={`${overlap.kind}-${overlap.skillIds.join("-")}`}>
                  <strong>{OVERLAPS[overlap.kind].title}</strong>
                  <p>{OVERLAPS[overlap.kind].detail}</p>
                  {overlap.sharedWords.length > 0 && <p>Both use these words: {overlap.sharedWords.join(", ")}.</p>}
                  {overlap.skillIds.map(find).filter((skill): skill is Skill => skill !== undefined).map((skill) => (
                    <div className="row top" key={skill.id}>
                      <span className="row-text"><strong>{skill.name}</strong><small>{skill.path}</small></span>
                      <button type="button" className="link-button" aria-label={`Open ${skill.name} at ${skill.path}`} disabled={Boolean(busy)} onClick={() => openEditor(skill.id, skill.name)}>Open</button>
                      <button type="button" className="link-button danger" aria-label={`Remove ${skill.name} at ${skill.path}`} disabled={Boolean(busy)} onClick={() => removeSkill(skill)}>Remove</button>
                    </div>
                  ))}
                </article>
              ))}
            </div></div>
          </section>

          <section className="panel">
            <div className="panel-heading"><h2>Quality</h2><Hint label="the score">The score checks how SKILL.md is written. It does not prove that the skill works.</Hint><SearchField aria-label="Filter skills" placeholder="Filter skills" value={filter} onChange={(event) => setFilter(event.target.value)} /></div>
            <div className="rows">
                {listed.map((item) => (
                  <div className="row top" key={item.skillId}>
                    <span className={`tag grade risk-${gradeRisk[item.grade]}`}>{item.grade} · {item.score}</span>
                    <div className="row-text">
                      <strong>{item.skillName}</strong>
                      {item.advice.length > 0 && (
                        <details>
                          <summary aria-label={`Advice for ${item.skillName}`}>{count(item.advice.length, "thing")} to improve</summary>
                          <ul>{item.advice.map((advice) => <li key={advice.text}>{advice.text} <small>(-{advice.points})</small></li>)}</ul>
                        </details>
                      )}
                    </div>
                    <button type="button" className="link-button" aria-label={`Edit ${item.skillName}`} disabled={Boolean(busy)} onClick={() => openEditor(item.skillId, item.skillName)}>Edit</button>
                  </div>
                ))}
                {matching.length === 0 && <div className="empty"><strong>No skill matches</strong></div>}
              {matching.length > listed.length && <div className="group"><button type="button" className="secondary" onClick={() => setShowAll(true)}>Show all {matching.length} skills</button></div>}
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
    <Dialog
      label="New skill"
      title="Create a skill"
      size="medium"
      closeOnBackdrop={false}
      onClose={cancelNewSkill}
      closeLabel="Close new skill"
      footer={<>
        <button type="button" className="secondary" onClick={cancelNewSkill}>Cancel</button>
        <button type="submit" form="new-skill-form" className="primary" disabled={Boolean(busy) || !complete}>Create skill</button>
      </>}
    >
        <form id="new-skill-form" onSubmit={(event) => { event.preventDefault(); createSkill(); }}>
          <label className="field">Name<input autoFocus maxLength={64} placeholder="release-notes" value={newSkill.name} onChange={(event) => set({ name: event.target.value })} /><small>Saved in lower case, with hyphens instead of spaces.</small></label>
          <label className="field">What does it do?<textarea rows={2} maxLength={900} placeholder="Writes release notes from the git history." value={newSkill.description} onChange={(event) => set({ description: event.target.value })} /></label>
          <label className="field">Use when...<textarea rows={2} maxLength={900} placeholder="the user asks for release notes or a changelog" value={newSkill.whenToUse} onChange={(event) => set({ whenToUse: event.target.value })} /><small>Agents choose a skill by these two texts.</small></label>
          <label className="field">Instructions (optional)<textarea className="code" rows={8} spellCheck={false} placeholder={"## Steps\n\n1. ..."} value={newSkill.instructions} onChange={(event) => set({ instructions: event.target.value })} /></label>
          <label className="field">Category (optional)<input maxLength={48} list="health-categories" value={newSkill.category} onChange={(event) => set({ category: event.target.value })} /></label>
          <datalist id="health-categories">{[...new Set(categories)].sort().map((category) => <option key={category} value={category} />)}</datalist>
          {dialogError && <Alert>{dialogError}</Alert>}
        </form>
    </Dialog>
  );
}

function EditorDialog({ part, busy }: { part: Props["part"]; busy: string }) {
  const { closeEditor, dialogError, draft, reloadEditor, saveEditor, setDraft, skillDocument, unsaved } = part;
  if (!skillDocument) return null;

  return (
    <Dialog
      label={`Edit ${skillDocument.skillName}`}
      eyebrow="SKILL.md"
      title={skillDocument.skillName}
      size="large"
      closeOnBackdrop={false}
      onClose={closeEditor}
      closeLabel="Close editor"
      footer={<>
        <span role="status">{unsaved ? "Unsaved changes" : "No unsaved changes"}</span>
        <button type="button" className="secondary" disabled={Boolean(busy)} onClick={reloadEditor}>Load again from disk</button>
        <button type="button" className="secondary" onClick={closeEditor}>Close</button>
        <button type="button" className="primary" disabled={Boolean(busy) || !unsaved || !draft.trim()} onClick={saveEditor}>Save</button>
      </>}
    >
        <textarea
          className="code editor"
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
          <details className="files">
            <summary>{count(skillDocument.files.length, "other file")} in this skill</summary>
            <ul>{skillDocument.files.map((file) => <li key={file.name}>{file.name} <small>{size(file.bytes)}</small></li>)}</ul>
          </details>
        )}
        {dialogError && <Alert>{dialogError}</Alert>}
    </Dialog>
  );
}
