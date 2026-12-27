import type { ViewProps } from "../../hooks/useUasm";
import { Dialog } from "../ui/Dialog";
import { Findings } from "../ui/Findings";

export function SecurityReportDialog({ app }: ViewProps) {
  const { activeSecurityReport: report, setActiveSecurityReport } = app;
  if (!report) return null;

  return (
    <Dialog eyebrow="Security report" title={report.skillName} size="medium" onClose={() => setActiveSecurityReport(null)}>
      <p><span className={`tag risk-${report.riskLevel}`}>{report.riskLevel} risk</span> · {report.findings.length} {report.findings.length === 1 ? "finding" : "findings"}</p>
      {report.findings.length === 0 ? <div className="empty"><strong>No rule matches found</strong><p>This does not guarantee that the skill is safe.</p></div> : (
        <Findings findings={report.findings} />
      )}
      <p className="footnote">{report.disclaimer}</p>
    </Dialog>
  );
}
