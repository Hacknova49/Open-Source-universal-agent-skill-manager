import type { ViewProps } from "../../hooks/useUasm";

export function SecurityReportDialog({ app }: ViewProps) {
  const { activeSecurityReport, setActiveSecurityReport } = app;
  if (!activeSecurityReport) return null;

  return (
    <div className="overlay" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) setActiveSecurityReport(null); }}>
      <section className="dialog security-dialog" role="dialog" aria-modal="true">
        <div className="dialog-head"><div><p className="eyebrow">SECURITY REPORT</p><h2>{activeSecurityReport.skillName}</h2></div><button onClick={() => setActiveSecurityReport(null)}>×</button></div>
        <p><span className={`tag risk-${activeSecurityReport.riskLevel}`}>{activeSecurityReport.riskLevel} risk</span> · {activeSecurityReport.findings.length} finding(s)</p>
        {activeSecurityReport.findings.length === 0 ? <div className="empty report-empty"><strong>No rule matches found</strong><p>This does not guarantee that the skill is safe.</p></div> : (
          <ul className="report-findings">{activeSecurityReport.findings.map((finding, index) => <li key={`${finding.file}-${index}`}><span className={`tag risk-${finding.severity}`}>{finding.severity}</span><strong>{finding.category}</strong><small>{finding.file}</small><p>{finding.description}</p></li>)}</ul>
        )}
        <p className="launcher-note">{activeSecurityReport.disclaimer}</p>
      </section>
    </div>
  );
}
