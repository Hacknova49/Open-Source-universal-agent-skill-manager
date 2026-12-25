import type { ViewProps } from "../../hooks/useUasm";
import { Dialog } from "../ui/Dialog";

export function SecurityReportDialog({ app }: ViewProps) {
  const { activeSecurityReport: report, setActiveSecurityReport } = app;
  if (!report) return null;

  return (
    <Dialog eyebrow="Security report" title={report.skillName} size="medium" onClose={() => setActiveSecurityReport(null)}>
      <p><span className={`tag risk-${report.riskLevel}`}>{report.riskLevel} risk</span> · {report.findings.length} {report.findings.length === 1 ? "finding" : "findings"}</p>
      {report.findings.length === 0 ? <div className="empty"><strong>No rule matches found</strong><p>This does not guarantee that the skill is safe.</p></div> : (
        <ul className="findings">{report.findings.map((finding, index) => <li key={`${finding.file}-${index}`}><span className={`tag risk-${finding.severity}`}>{finding.severity}</span><strong>{finding.category}</strong><small>{finding.file}</small><p>{finding.description}</p></li>)}</ul>
      )}
      <p className="footnote">{report.disclaimer}</p>
    </Dialog>
  );
}
