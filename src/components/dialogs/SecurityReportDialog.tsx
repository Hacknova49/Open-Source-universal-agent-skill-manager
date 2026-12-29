import type { ViewProps } from "../../hooks/useUasm";
import { Dialog } from "../ui/Dialog";
import { Findings } from "../ui/Findings";

export function SecurityReportDialog({ app, state }: ViewProps) {
  const { activeSecurityReport: report, agentsUsing, busy, markReviewed, setActiveSecurityReport, showFolder, statusOf, turnOffEverywhere } = app;
  if (!report) return null;
  const close = () => setActiveSecurityReport(null);
  const skill = state.skills.find((item) => item.id === report.skillId);
  const status = statusOf(report.skillId);
  const using = agentsUsing(report.skillId);

  return (
    <Dialog
      eyebrow="Security report"
      title={report.skillName}
      size="medium"
      onClose={close}
      footer={skill && <>
        <button type="button" className="secondary" onClick={() => showFolder(skill.path)}>Open folder</button>
        {using.length > 0 && <button type="button" className="secondary" disabled={Boolean(busy)} onClick={() => turnOffEverywhere(skill.id, skill.name)}>Turn off for all agents</button>}
        {status && !status.changed && !status.reviewed && report.riskLevel !== "low" && <button type="button" className="primary" disabled={Boolean(busy)} onClick={async () => { await markReviewed(skill.id, true); close(); }}>Mark as reviewed</button>}
      </>}
    >
      <p><span className={`tag risk-${report.riskLevel}`}>{report.riskLevel} risk</span> · {report.findings.length} {report.findings.length === 1 ? "finding" : "findings"}{using.length > 0 && ` · On in ${using.map((agent) => agent.name).join(", ")}`}{status && status.inspectedAt > 0 && ` · Scanned ${new Date(status.inspectedAt * 1000).toLocaleDateString()}`}</p>
      {report.findings.length === 0 ? <div className="empty"><strong>No rule matches found</strong><p>This does not guarantee that the skill is safe.</p></div> : (
        <Findings findings={report.findings} />
      )}
      <p className="footnote">{report.disclaimer}</p>
    </Dialog>
  );
}
