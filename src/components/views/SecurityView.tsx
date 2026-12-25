import { RotateCw } from "lucide-react";
import type { ViewProps } from "../../hooks/useUasm";
import { Hint } from "../ui/Hint";
import { Monogram } from "../ui/controls";

export function SecurityView({ app, state }: ViewProps) {
  const { inspectSkill, securityReports, setActiveSecurityReport } = app;

  return (
    <section className="panel narrow">
      <div className="panel-heading"><h2>Skills</h2><Hint label="the inspection">Checks for suspicious instructions, credential patterns, shell commands, network references, scripts, and programs. “Low risk” means that no rule matched, not that a skill is safe. UASM does not execute skill files.</Hint></div>
      <div className="rows">
        {state.skills.length === 0 && <div className="empty"><strong>No skills to inspect</strong></div>}
        {state.skills.map((skill) => {
          const report = securityReports.find((item) => item.skillId === skill.id);
          return (
            <div className="row" key={skill.id}>
              <Monogram name={skill.name} />
              <span className="row-text"><strong>{skill.name}</strong></span>
              {report ? <>
                <button type="button" className={`tag risk-${report.riskLevel}`} aria-label={`Details for ${skill.name}: ${report.riskLevel} risk`} title={`${report.findings.length} ${report.findings.length === 1 ? "finding" : "findings"}. Show details`} onClick={() => setActiveSecurityReport(report)}>{report.riskLevel} risk</button>
                <button type="button" className="icon-button" aria-label={`Rescan ${skill.name}`} title="Rescan" onClick={() => inspectSkill(skill)}><RotateCw aria-hidden /></button>
              </> : <button type="button" className="link-button" aria-label={`Inspect ${skill.name}`} onClick={() => inspectSkill(skill)}>Inspect</button>}
            </div>
          );
        })}
      </div>
    </section>
  );
}
