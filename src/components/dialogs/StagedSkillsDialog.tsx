import type { ViewProps } from "../../hooks/useUasm";

export function StagedSkillsDialog({ app }: ViewProps) {
  const { installStagedSkill, readSkill, setStagedSkills, stagedSkills } = app;
  if (stagedSkills.length === 0) return null;

  return (
    <div className="overlay" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) setStagedSkills([]); }}>
      <section className="dialog staged-dialog" role="dialog" aria-modal="true">
        <div className="dialog-head"><div><p className="eyebrow">SKILL PREVIEW</p><h2>Review skills before installing</h2></div><button onClick={() => setStagedSkills([])}>×</button></div>
        <p>These files were inspected locally. Review findings before choosing which skills to import.</p>
        <div className="staged-list">
          {stagedSkills.map((item) => (
            <article className="staged-item" key={item.skill.path}>
              <div className="staged-heading"><strong>{item.skill.name}</strong><span className={`tag risk-${item.securityReport.riskLevel}`}>{item.securityReport.riskLevel} risk</span></div>
              <p>{item.skill.description}</p>
              {item.securityReport.findings.length === 0 ? <small>No rule matches found; this is not a guarantee of safety.</small> : (
                <ul>{item.securityReport.findings.map((finding, index) => <li key={`${finding.file}-${index}`}><strong>{finding.category}:</strong> {finding.description} <small>({finding.file})</small></li>)}</ul>
              )}
              <button className="primary" onClick={() => installStagedSkill(item)}>Install reviewed skill</button>
              <button className="text-button directory-option" aria-label={`Read SKILL.md of ${item.skill.name}`} onClick={() => readSkill(item.skill)}>Read SKILL.md</button>
            </article>
          ))}
        </div>
        <p className="launcher-note">{stagedSkills[0]?.securityReport.disclaimer}</p>
      </section>
    </div>
  );
}
