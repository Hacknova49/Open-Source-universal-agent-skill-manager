import { useState } from "react";
import "../../styles/backup.css";
import type { AppState } from "../../types";
import type { GitBackupItem } from "../../types/gitBackup";
import type { useGitBackup } from "../../hooks/useGitBackup";
import type { Uasm } from "../../hooks/useUasm";

type Part = ReturnType<typeof useGitBackup>;
type Props = { part: Part; app: Uasm; state: AppState };

const time = (seconds: number) => new Date(seconds * 1000).toLocaleString();
const CHANGES = { added: "Added", changed: "Changed", removed: "Removed" };
const KINDS: Record<GitBackupItem["kind"], string> = {
  conflict: "Two versions",
  risk: "Not brought in",
  secret: "Not uploaded",
  skipped: "Skipped",
};

export function BackupView({ part, app }: Props) {
  const { busy } = app;
  const { status } = part;

  if (!status) return <div className="empty large"><strong>Loading the backup...</strong></div>;

  return (
    <>
      {!status.gitAvailable && (
        <div className="global-directory-notice">
          <span><strong>Git is not installed.</strong> The backup uses the Git program. Install it from git-scm.com, then open this page again.</span>
        </div>
      )}
      {status.url === null ? <ConnectPanel part={part} busy={busy} available={status.gitAvailable} /> : (
        <div className="backup-sections">
          <SyncPanel part={part} busy={busy} />
          {status.items.length > 0 && (
            <section className="panel">
              <div className="panel-heading"><h2>Left out of the synchronization</h2></div>
              <div className="settings-body">
                {status.items.map((item) => <ItemCard key={item.skill} item={item} part={part} busy={busy} />)}
              </div>
            </section>
          )}
          <HistoryPanel part={part} busy={busy} />
        </div>
      )}
      <VersionDialog part={part} busy={busy} />
    </>
  );
}

function PrivacyNote() {
  return <p className="directory-warning">Use a private repository. Everything written inside your skills is uploaded and stays in the repository's history. UASM looks for common keys and passwords first, but cannot find all of them.</p>;
}

function ConnectPanel({ part, busy, available }: { part: Part; busy: string; available: boolean }) {
  const { connect, setUrl, url } = part;
  const [understood, setUnderstood] = useState(false);

  return (
    <section className="panel backup-connect">
      <div className="panel-heading"><h2>Connect a repository</h2></div>
      <form className="settings-body" onSubmit={(event) => { event.preventDefault(); connect(); }}>
        <p>Create an empty, private repository, for example on GitHub or GitLab, without a README file. Paste its address here. On your other computers, use the same address, and UASM keeps the libraries in step.</p>
        <input aria-label="Repository address" placeholder="https://github.com/name/library.git or git@github.com:name/library.git" spellCheck={false} value={url} onChange={(event) => setUrl(event.target.value)} />
        <p>Git signs in with its own credential manager or your SSH key. Do not put a password or token in the address; UASM never asks for one.</p>
        <PrivacyNote />
        <label className="backup-check">
          <input type="checkbox" checked={understood} onChange={(event) => setUnderstood(event.target.checked)} />
          <span>The repository is private, and my skills may be uploaded to it.</span>
        </label>
        <button type="submit" className="primary wide" disabled={Boolean(busy) || !available || !understood || !url.trim()}>Connect and synchronize</button>
      </form>
    </section>
  );
}

function SyncPanel({ part, busy }: { part: Part; busy: string }) {
  const { disconnect, setAutomatic, status, syncNow } = part;
  if (!status) return null;
  const pending = status.pendingChanges;

  return (
    <section className="panel">
      <div className="panel-heading"><h2>Repository</h2><button onClick={disconnect} disabled={Boolean(busy)}>Disconnect</button></div>
      <div className="settings-body">
        <div className="settings-path">{status.url}</div>
        <div className="storage-summary">Last synchronized <strong>{status.lastSync === null ? "Never" : time(status.lastSync)}</strong></div>
        <div className="storage-summary">Changes on this computer <strong>{pending === 0 ? "None" : `${pending} ${pending === 1 ? "skill" : "skills"}`}</strong></div>
        {status.lastError && <div className="alert backup-alert" role="alert">The last synchronization failed. {status.lastError}</div>}
        <label className="backup-check">
          <input type="checkbox" checked={status.automatic} disabled={Boolean(busy)} onChange={(event) => setAutomatic(event.target.checked)} />
          <span>Synchronize automatically<small>Every 15 minutes while UASM runs, also from the tray.</small></span>
        </label>
        <PrivacyNote />
        <button className="primary wide" onClick={syncNow} disabled={Boolean(busy) || !status.gitAvailable}>Synchronize now</button>
      </div>
    </section>
  );
}

function ItemCard({ item, part, busy }: { item: GitBackupItem; part: Part; busy: string }) {
  const { approve, resolveConflict } = part;
  const report = item.securityReport;
  const waiting = Boolean(busy);

  return (
    <article className="staged-item">
      <div className="staged-heading">
        <strong>{item.skill}</strong>
        <span className="backup-tags">
          {report && <span className={`tag risk-${report.riskLevel}`}>{report.riskLevel} risk</span>}
          <span className="tag">{KINDS[item.kind]}</span>
        </span>
      </div>
      <p>{item.detail}</p>
      {report && report.findings.length > 0 && (
        <details>
          <summary>{report.findings.length} {report.findings.length === 1 ? "finding" : "findings"} in the version from the backup</summary>
          <ul>{report.findings.map((finding, index) => <li key={`${finding.file}-${index}`}><strong>{finding.category}:</strong> {finding.description} <small>({finding.file})</small></li>)}</ul>
        </details>
      )}
      {item.kind === "conflict" && (
        <div className="backup-actions">
          <button className="secondary" aria-label={`Keep my version of ${item.skill}`} disabled={waiting} onClick={() => resolveConflict(item, "mine")}>{item.missingHere ? "Keep it deleted" : "Keep mine"}</button>
          <button className="secondary" aria-label={`Use the other version of ${item.skill}`} disabled={waiting} onClick={() => resolveConflict(item, "other")}>{item.missingThere ? "Delete it here too" : "Use the other version"}</button>
          {!item.missingHere && !item.missingThere && <button className="secondary" aria-label={`Keep both versions of ${item.skill}`} disabled={waiting} onClick={() => resolveConflict(item, "both")}>Keep both</button>}
        </div>
      )}
      {item.kind === "risk" && <div className="backup-actions"><button className="secondary" aria-label={`Bring in ${item.skill}`} disabled={waiting} onClick={() => approve(item)}>Bring it in anyway</button></div>}
      {item.kind === "secret" && <div className="backup-actions"><button className="secondary" aria-label={`Upload ${item.skill}`} disabled={waiting} onClick={() => approve(item)}>Upload it anyway</button></div>}
    </article>
  );
}

function HistoryPanel({ part, busy }: { part: Part; busy: string }) {
  const { history, openVersion } = part;

  return (
    <section className="panel">
      <div className="panel-heading"><h2>History</h2></div>
      <div className="settings-body">
        {history.length === 0 ? <p>No backups yet.</p> : (
          <div>
            {history.map((entry) => (
              <div className="backup-entry" key={entry.commit}>
                <span>
                  <strong>{time(entry.date)}</strong>
                  <small>{entry.message}</small>
                  <small>{entry.changes.length === 0 ? "Categories, tags or presets" : entry.changes.map((change) => `${CHANGES[change.change]} ${change.skill}`).join(", ")}</small>
                </span>
                <button className="text-button directory-option" aria-label={`Restore from ${time(entry.date)}`} disabled={Boolean(busy)} onClick={() => openVersion(entry)}>Restore...</button>
              </div>
            ))}
          </div>
        )}
      </div>
    </section>
  );
}

function VersionDialog({ part, busy }: { part: Part; busy: string }) {
  const { closeVersion, dialogError, restoreLibrary, restoreSkill, version } = part;
  if (!version) return null;
  const changed = version.skills.filter((item) => item.status !== "same");

  return (
    <div className="overlay" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget && !busy) closeVersion(); }}>
      <section className="dialog wide-dialog" role="dialog" aria-modal="true" aria-label="Restore from backup">
        <div className="dialog-head"><div><p className="eyebrow">RESTORE</p><h2>{time(version.entry.date)}</h2></div><button onClick={closeVersion} aria-label="Close restore">×</button></div>
        <p>{changed.length === 0 ? "Your library already has every skill of this version." : "These skills are different or missing in your library. Skills that this version does not have are never deleted."}</p>
        {changed.length > 0 && (
          <div className="backup-version">
            {changed.map((item) => (
              <div className="backup-entry" key={item.skill}>
                <span><strong>{item.skill}</strong><small>{item.status === "missing" ? "Not in your library" : "Different in your library"}</small></span>
                <button className="text-button directory-option" aria-label={`Restore ${item.skill}`} disabled={Boolean(busy)} onClick={() => restoreSkill(item.skill)}>Restore</button>
              </div>
            ))}
          </div>
        )}
        {dialogError && <div className="alert backup-alert" role="alert">{dialogError}</div>}
        <div className="dialog-actions backup-dialog-actions">
          <button className="secondary" onClick={closeVersion}>Close</button>
          <button className="primary" disabled={Boolean(busy) || changed.length === 0} onClick={restoreLibrary}>Restore all of them</button>
        </div>
      </section>
    </div>
  );
}
