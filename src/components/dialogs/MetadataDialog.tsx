import type { ViewProps } from "../../hooks/useUasm";
import { Dialog } from "../ui/Dialog";

export function MetadataDialog({ app }: ViewProps) {
  const { busy, metadataSkill, readSkill, securityReports, setMetadataSkill } = app;
  if (!metadataSkill) return null;
  const report = securityReports.find((item) => item.skillId === metadataSkill.id);

  return (
    <Dialog
      label={`${metadataSkill.name} metadata`}
      eyebrow="Skill details"
      title={metadataSkill.name}
      size="medium"
      onClose={() => setMetadataSkill(null)}
      closeLabel="Close metadata"
      footer={<button type="button" className="secondary" disabled={Boolean(busy)} onClick={() => readSkill(metadataSkill)}>Read SKILL.md</button>}
    >
      <p>{metadataSkill.description}</p>
      <dl className="metadata">
        <div><dt>Version</dt><dd>{metadataSkill.version || "Not specified"}</dd></div>
        <div><dt>Author</dt><dd>{metadataSkill.author || "Not specified"}</dd></div>
        <div><dt>Category</dt><dd>{metadataSkill.category}</dd></div>
        <div><dt>Source</dt><dd>{metadataSkill.source}</dd></div>
        <div><dt>Declared compatibility</dt><dd>{metadataSkill.compatibility.length ? metadataSkill.compatibility.join(", ") : "Not specified"}</dd></div>
        <div><dt>Dependencies</dt><dd>{metadataSkill.dependencies.length ? metadataSkill.dependencies.join(", ") : "None specified"}</dd></div>
        <div className="full"><dt>Security status</dt><dd>{report ? `${report.riskLevel} risk · ${report.findings.length} ${report.findings.length === 1 ? "finding" : "findings"}` : "Not inspected"}</dd></div>
        <div className="full"><dt>Central path</dt><dd>{metadataSkill.path}</dd></div>
      </dl>
    </Dialog>
  );
}
