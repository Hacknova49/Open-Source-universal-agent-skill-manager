import type { ViewProps } from "../../hooks/useUasm";

export function SecurityView({ app, state }: ViewProps) {
  const { inspectSkill, securityReports, setActiveSecurityReport } = app;

  return (
    <section className="panel security-panel">
      <div className="panel-heading"><h2>Static skill inspection</h2></div>
      <p className="security-intro">Checks for suspicious instructions, credential patterns, shell commands, network references, scripts, and programs. “Low risk” means that no rule matched, not that a skill is safe. UASM does not execute skill files.</p>
      {state.skills.length === 0 ? (
        <div className="empty"><strong>No skills to inspect</strong><p>Import a skill to get started.</p></div>
      ) : (
        <div className="security-list">
          {state.skills.map((skill) => {
            const report = securityReports.find((item) => item.skillId === skill.id);
            return (
              <div className="security-row" key={skill.id}>
                <span className="security-skill"><strong>{skill.name}</strong><small>{report ? `${report.findings.length} finding(s)` : "Not inspected"}</small></span>
                {report && <span className={`tag risk-${report.riskLevel}`}>{report.riskLevel} risk</span>}
                <button className="secondary" onClick={() => inspectSkill(skill)}>{report ? "Rescan" : "Inspect"}</button>
                {report && <button className="text-button" onClick={() => setActiveSecurityReport(report)}>Details</button>}
              </div>
            );
          })}
        </div>
      )}
    </section>
  );
}
