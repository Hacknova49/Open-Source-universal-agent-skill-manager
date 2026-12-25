import type { ViewProps } from "../../hooks/useUasm";
import { Dialog } from "../ui/Dialog";

export function StagedSkillsDialog({ app }: ViewProps) {
  const { busy, installStagedSkill, readSkill, setStagedSkills, stagedSkills } = app;
  if (stagedSkills.length === 0) return null;

  return (
    <Dialog title="Review skills before installing" size="medium" onClose={() => setStagedSkills([])}>
      <p>These files were inspected locally. Review findings before choosing which skills to import.</p>
      {stagedSkills.map((item) => (
        <article className="review" key={item.skill.path}>
          <div className="review-head"><strong>{item.skill.name}</strong><span className={`tag risk-${item.securityReport.riskLevel}`}>{item.securityReport.riskLevel} risk</span></div>
          <p>{item.skill.description}</p>
          {item.securityReport.findings.length === 0 ? <small>No rule matches found; this is not a guarantee of safety.</small> : (
            <ul>{item.securityReport.findings.map((finding, index) => <li key={`${finding.file}-${index}`}><strong>{finding.category}:</strong> {finding.description} <small>({finding.file})</small></li>)}</ul>
          )}
          <div className="review-actions">
            <button type="button" className="primary" disabled={Boolean(busy)} onClick={() => installStagedSkill(item)}>Install reviewed skill</button>
            <button type="button" className="secondary" aria-label={`Read SKILL.md of ${item.skill.name}`} onClick={() => readSkill(item.skill)}>Read SKILL.md</button>
          </div>
        </article>
      ))}
      <p className="footnote">{stagedSkills[0].securityReport.disclaimer}</p>
    </Dialog>
  );
}
