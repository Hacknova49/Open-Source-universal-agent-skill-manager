import { useState } from "react";
import type { ViewProps } from "../../hooks/useUasm";
import { Dialog } from "../ui/Dialog";
import { Findings } from "../ui/Findings";
import { SearchField } from "../ui/controls";

/** Large collections have thousands of skills, which are too many to draw at once. */
const SHOWN = 100;

export function StagedSkillsDialog({ app, state }: ViewProps) {
  // Mounted anew for every preview, so a search does not carry over to the next one.
  return app.stagedSkills.length === 0 ? null : <StagedSkills app={app} state={state} />;
}

function StagedSkills({ app, state }: ViewProps) {
  const { busy, installStagedSkill, readSkill, setStagedSkills, showFolder, stagedSkills } = app;
  const [query, setQuery] = useState("");
  const words = query.trim().toLowerCase();
  const matches = stagedSkills.filter(({ skill }) => `${skill.name} ${skill.description}`.toLowerCase().includes(words));

  return (
    <Dialog title="Review skills before installing" size="medium" onClose={() => setStagedSkills([])}>
      <p>These files were inspected locally. Review findings before choosing which skills to import.</p>
      {(stagedSkills.length > 10 || query) && <SearchField aria-label="Search downloaded skills" value={query} onChange={(event) => setQuery(event.target.value)} placeholder={`Search ${stagedSkills.length.toLocaleString()} skills`} />}
      {matches.length === 0 && <p>No downloaded skill matches this search.</p>}
      {matches.slice(0, SHOWN).map((item) => (
        <article className="review" key={item.skill.path}>
          <div className="review-head"><strong>{item.skill.name}</strong><span className={`tag risk-${item.securityReport.riskLevel}`}>{item.securityReport.riskLevel} risk</span></div>
          <p>{item.skill.description}</p>
          {item.securityReport.findings.length === 0 ? <small>No rule matches found; this is not a guarantee of safety.</small> : (
            <Findings findings={item.securityReport.findings} />
          )}
          <div className="review-actions">
            <button type="button" className="primary" disabled={Boolean(busy)} onClick={() => installStagedSkill(item)}>Install reviewed skill</button>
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
