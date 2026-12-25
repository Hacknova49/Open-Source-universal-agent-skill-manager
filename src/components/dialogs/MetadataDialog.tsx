import type { ViewProps } from "../../hooks/useUasm";

export function MetadataDialog({ app }: ViewProps) {
  const { busy, metadataSkill, readSkill, securityReports, setMetadataSkill } = app;
  if (!metadataSkill) return null;

  return (
    <div className="overlay" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) setMetadataSkill(null); }}>
      <section className="dialog metadata-dialog" role="dialog" aria-modal="true" aria-label={`${metadataSkill.name} metadata`}>
        <div className="dialog-head"><div><p className="eyebrow">SKILL METADATA</p><h2>{metadataSkill.name}</h2></div><button onClick={() => setMetadataSkill(null)} aria-label="Close metadata">×</button></div>
        <p>{metadataSkill.description}</p>
        <dl className="metadata-grid">
          <div><dt>Version</dt><dd>{metadataSkill.version || "Not specified"}</dd></div>
          <div><dt>Author</dt><dd>{metadataSkill.author || "Not specified"}</dd></div>
          <div><dt>Category</dt><dd>{metadataSkill.category}</dd></div>
          <div><dt>Source</dt><dd>{metadataSkill.source}</dd></div>
          <div><dt>Declared compatibility</dt><dd>{metadataSkill.compatibility.length ? metadataSkill.compatibility.join(", ") : "Not specified"}</dd></div>
          <div><dt>Dependencies</dt><dd>{metadataSkill.dependencies.length ? metadataSkill.dependencies.join(", ") : "None specified"}</dd></div>
          <div><dt>Security status</dt><dd>{(() => {
            const report = securityReports.find((item) => item.skillId === metadataSkill.id);
            return report ? `${report.riskLevel} risk · ${report.findings.length} finding(s)` : "Not inspected";
          })()}</dd></div>
          <div className="metadata-path"><dt>Central path</dt><dd>{metadataSkill.path}</dd></div>
        </dl>
        <div className="dialog-actions updates-actions"><button className="secondary" disabled={Boolean(busy)} onClick={() => readSkill(metadataSkill)}>Read SKILL.md</button></div>
      </section>
    </div>
  );
}
