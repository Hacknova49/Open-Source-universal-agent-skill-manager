import type { ViewProps } from "../../hooks/useUasm";

export function UpdatesDialog({ app, state }: ViewProps) {
  const { applySkillUpdates, busy, setSkillUpdates, skillUpdates } = app;
  if (!skillUpdates) return null;

  const available = skillUpdates.filter((update) => update.status === "update");
  const failed = skillUpdates.filter((update) => update.status === "error");
  // Edited or risky skills are updated one by one, after a look at what changes.
  const safe = available.filter((update) => !update.localChanges && update.securityReport?.riskLevel !== "high");
  const untracked = state.skills.length - skillUpdates.length;

  return (
    <div className="overlay" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) setSkillUpdates(null); }}>
      <section className="dialog staged-dialog" role="dialog" aria-modal="true" aria-label="Skill updates">
        <div className="dialog-head"><div><p className="eyebrow">SKILL UPDATES</p><h2>{available.length === 0 ? "No updates found" : `${available.length} ${available.length === 1 ? "update" : "updates"} available`}</h2></div><button onClick={() => setSkillUpdates(null)} aria-label="Close updates">×</button></div>
        <p>{skillUpdates.length} {skillUpdates.length === 1 ? "skill" : "skills"} checked on GitHub.{untracked > 0 ? ` ${untracked} ${untracked === 1 ? "skill has" : "skills have"} no known source; install ${untracked === 1 ? "it" : "them"} from GitHub or the marketplace to track updates.` : ""}</p>
        <div className="staged-list">
          {available.map((update) => (
            <article className="staged-item" key={update.skillId}>
              <div className="staged-heading"><strong>{update.skillName}</strong>{update.securityReport && <span className={`tag risk-${update.securityReport.riskLevel}`}>{update.securityReport.riskLevel} risk</span>}</div>
              <small>{update.source}</small>
              {update.localChanges && <p className="directory-warning">You edited this skill. Updating replaces your edits; your version is kept in Backups.</p>}
              <details>
                <summary>{update.files.length} {update.files.length === 1 ? "file differs" : "files differ"}</summary>
                <ul>{update.files.map(([file, change]) => <li key={file}>{file} <small>({change})</small></li>)}</ul>
              </details>
              {update.securityReport && update.securityReport.findings.length > 0 && (
                <details>
                  <summary>{update.securityReport.findings.length} {update.securityReport.findings.length === 1 ? "finding" : "findings"} in the new version</summary>
                  <ul>{update.securityReport.findings.map((finding, index) => <li key={`${finding.file}-${index}`}><strong>{finding.category}:</strong> {finding.description} <small>({finding.file})</small></li>)}</ul>
                </details>
              )}
              <button className="primary" aria-label={`Update ${update.skillName}`} disabled={Boolean(busy)} onClick={() => applySkillUpdates([update])}>Update</button>
            </article>
          ))}
          {failed.map((update) => (
            <article className="staged-item" key={update.skillId}><strong>{update.skillName}</strong><p>Could not be checked: {update.detail}</p></article>
          ))}
        </div>
        {safe.length > 1 && (
          <div className="dialog-actions updates-actions">
            <button className="primary" disabled={Boolean(busy)} onClick={() => applySkillUpdates(safe)}>Update {safe.length} skills without edits or high risk</button>
          </div>
        )}
      </section>
    </div>
  );
}
