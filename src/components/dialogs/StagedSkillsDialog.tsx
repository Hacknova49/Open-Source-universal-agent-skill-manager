import { useState } from "react";
import type { ViewProps } from "../../hooks/useUasm";
import { Dialog } from "../ui/Dialog";
import { Findings } from "../ui/Findings";
import { Alert, SearchField, tagColour } from "../ui/controls";

/** Large collections have thousands of skills, which are too many to draw at once. */
const SHOWN = 100;

export function StagedSkillsDialog({ app, state }: ViewProps) {
  // Mounted anew for every preview, so a search does not carry over to the next one.
  return app.stagedSkills.length === 0 ? null : <StagedSkills app={app} state={state} />;
}

function StagedSkills({ app, state }: ViewProps) {
  const { busy, error, groupNamed, groups, installStagedSkill, installStagedSkills, readSkill, setStagedSkills, showFolder, stagedSkills } = app;
  const [query, setQuery] = useState("");
  const [group, setGroup] = useState(stagedSkills[0].group ?? "");
  const words = query.trim().toLowerCase();
  const matches = stagedSkills.filter(({ skill }) => `${skill.name} ${skill.description} ${skill.tags.join(" ")}`.toLowerCase().includes(words));

  const safer = matches.filter((item) => item.securityReport.riskLevel !== "high");
  const risky = matches.length - safer.length;
  const scope = words ? "matching" : "all";

  return (
    <Dialog
      title="Review skills before installing"
      size="medium"
      onClose={() => setStagedSkills([])}
      footer={stagedSkills.length > 1 && matches.length > 0 && <>
        <span>{matches.length.toLocaleString()} {matches.length === 1 ? "skill" : "skills"}{risky > 0 && `, ${risky.toLocaleString()} high risk`}</span>
        {risky > 0 && safer.length > 0 && <button type="button" className="secondary" disabled={Boolean(busy)} onClick={() => installStagedSkills(safer, group)}>Install without high risk ({safer.length})</button>}
        <button type="button" className="primary" disabled={Boolean(busy)} onClick={() => installStagedSkills(matches, group)}>Install {scope} ({matches.length})</button>
      </>}
    >
      {error && <Alert>{error}</Alert>}
      <p>These files were inspected locally. Review findings before choosing which skills to import.</p>
      <label className="field">
        Skill group (optional)
        <input list="install-groups" maxLength={60} placeholder="For example Blender" value={group} onChange={(event) => setGroup(event.target.value)} />
        <small>{groupNamed(group) ? "The skills you install are added to this group." : "The skills you install are put into this group, so you can switch them together."}</small>
      </label>
      <datalist id="install-groups">{groups.map((item) => <option key={item.id} value={item.name} />)}</datalist>
      {(stagedSkills.length > 10 || query) && <SearchField aria-label="Search downloaded skills" value={query} onChange={(event) => setQuery(event.target.value)} placeholder={`Search ${stagedSkills.length.toLocaleString()} skills`} />}
      {matches.length === 0 && <p>No downloaded skill matches this search.</p>}
      {matches.slice(0, SHOWN).map((item) => (
        <article className="review" key={item.skill.path}>
          <div className="review-head"><strong>{item.skill.name}</strong><span className={`tag risk-${item.securityReport.riskLevel}`}>{item.securityReport.riskLevel} risk</span></div>
          <p>{item.skill.description}</p>
          {item.skill.tags.length > 0 && <div className="tags" aria-label="Automatic tags">{item.skill.tags.map((tag) => <span key={tag} className={`tag pill ${tagColour(tag)}`}>{tag}</span>)}</div>}
          {item.securityReport.findings.length === 0 ? <small>No rule matches found; this is not a guarantee of safety.</small> : (
            <Findings findings={item.securityReport.findings} />
          )}
          <div className="review-actions">
            <button type="button" className="primary" disabled={Boolean(busy)} onClick={() => installStagedSkill(item, group)}>Install reviewed skill</button>
            <button type="button" className="secondary" aria-label={`Read SKILL.md of ${item.skill.name}`} onClick={() => readSkill(item.skill)}>Read SKILL.md</button>
            <button type="button" className="secondary" aria-label={`Show the files of ${item.skill.name}`} onClick={() => showFolder(item.skill.path)}>Show files</button>
          </div>
        </article>
      ))}
      {matches.length > SHOWN && <p>Showing {SHOWN} of {matches.length.toLocaleString()} skills. Search to find the others.</p>}
      <p className="footnote">Downloaded to {state.downloadsPath} for this review. Skills you install are saved in {state.skillsPath}.</p>
      <p className="footnote">{stagedSkills[0].securityReport.disclaimer}</p>
    </Dialog>
  );
}
