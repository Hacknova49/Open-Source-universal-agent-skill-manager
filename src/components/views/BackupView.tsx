import { useState } from "react";
import { TriangleAlert } from "lucide-react";
import type { AppState } from "../../types";
import type { GitBackupItem } from "../../types/gitBackup";
import type { useGitBackup } from "../../hooks/useGitBackup";
import type { Uasm } from "../../hooks/useUasm";
import { Dialog } from "../ui/Dialog";
import { Hint } from "../ui/Hint";
import { Alert, Switch } from "../ui/controls";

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
        <div className="notice warning">
          <TriangleAlert aria-hidden />
          <span><strong>Git is not installed.</strong> The backup uses the Git program. Install it from git-scm.com, then open this page again.</span>
        </div>
      )}
      {status.url === null ? <ConnectPanel part={part} busy={busy} available={status.gitAvailable} /> : (
        <div className="stack narrow">
          <SyncPanel part={part} busy={busy} />
          {status.items.length > 0 && (
            <section className="panel">
              <div className="panel-heading"><h2>Needs your decision</h2></div>
              <div className="rows"><div className="group">
                {status.items.map((item) => <ItemCard key={item.skill} item={item} part={part} busy={busy} />)}
              </div></div>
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
  return <p className="warning-text">Use a private repository. Everything written inside your skills is uploaded and stays in the repository's history. UASM looks for common keys and passwords first, but cannot find all of them.</p>;
}

function ConnectPanel({ part, busy, available }: { part: Part; busy: string; available: boolean }) {
  const { connect, setUrl, url } = part;
  const [understood, setUnderstood] = useState(false);

  return (
    <section className="panel narrow">
      <div className="panel-heading"><h2>Connect a repository</h2><Hint label="the repository">Create it without a README file, for example on GitHub or GitLab. Use the same address on your other computers, and UASM keeps the libraries in step. Git signs in with its own credential manager or your SSH key. Do not put a password or token in the address; UASM never asks for one.</Hint></div>
      <div className="rows"><form className="group" onSubmit={(event) => { event.preventDefault(); connect(); }}>
        <p>Paste the address of an empty, private repository.</p>
        <input aria-label="Repository address" placeholder="https://github.com/name/library.git or git@github.com:name/library.git" spellCheck={false} value={url} onChange={(event) => setUrl(event.target.value)} />
        <PrivacyNote />
        <div className="options"><label>
          <input type="checkbox" checked={understood} onChange={(event) => setUnderstood(event.target.checked)} />
          <span>The repository is private, and my skills may be uploaded to it.</span>
        </label></div>
        <button type="submit" className="primary wide" disabled={Boolean(busy) || !available || !understood || !url.trim()}>Connect and synchronize</button>
      </form></div>
    </section>
  );
}

function SyncPanel({ part, busy }: { part: Part; busy: string }) {
  const { disconnect, setAutomatic, status, syncNow } = part;
  if (!status) return null;
  const pending = status.pendingChanges;

  return (
    <section className="panel">
      <div className="panel-heading"><h2>Repository</h2><Hint label="privacy">Everything written inside your skills is uploaded and stays in the repository's history, so keep it private. UASM looks for common keys and passwords first, but cannot find all of them.</Hint><button type="button" className="link-button danger" onClick={disconnect} disabled={Boolean(busy)}>Disconnect</button></div>
      <div className="rows">
        {status.lastError && <div className="group"><Alert>The last synchronization failed. {status.lastError}</Alert></div>}
        <div className="row">
          <span className="row-text"><strong>{status.url}</strong><small>{status.lastSync === null ? "Never synchronized" : `Synchronized ${time(status.lastSync)}`}{pending > 0 && ` · ${pending} ${pending === 1 ? "change" : "changes"} waiting`}</small></span>
          <button type="button" className="primary" onClick={syncNow} disabled={Boolean(busy) || !status.gitAvailable}>Synchronize now</button>
        </div>
        <div className="row">
          <span className="row-text"><strong>Synchronize automatically</strong><small>Every 15 minutes.</small></span>
          <Switch label="Synchronize automatically" checked={status.automatic} disabled={Boolean(busy)} onChange={setAutomatic} />
        </div>
      </div>
    </section>
  );
}

function ItemCard({ item, part, busy }: { item: GitBackupItem; part: Part; busy: string }) {
  const { approve, resolveConflict } = part;
  const report = item.securityReport;
  const waiting = Boolean(busy);

  return (
    <article className="review">
      <div className="review-head">
        <strong>{item.skill}</strong>
        <span className="tags">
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
        <div className="review-actions">
          <button type="button" className="secondary" aria-label={`Keep my version of ${item.skill}`} disabled={waiting} onClick={() => resolveConflict(item, "mine")}>{item.missingHere ? "Keep it deleted" : "Keep mine"}</button>
          <button type="button" className="secondary" aria-label={`Use the other version of ${item.skill}`} disabled={waiting} onClick={() => resolveConflict(item, "other")}>{item.missingThere ? "Delete it here too" : "Use the other version"}</button>
          {!item.missingHere && !item.missingThere && <button type="button" className="secondary" aria-label={`Keep both versions of ${item.skill}`} disabled={waiting} onClick={() => resolveConflict(item, "both")}>Keep both</button>}
        </div>
      )}
      {item.kind === "risk" && <div className="review-actions"><button type="button" className="secondary" aria-label={`Bring in ${item.skill}`} disabled={waiting} onClick={() => approve(item)}>Bring it in anyway</button></div>}
      {item.kind === "secret" && <div className="review-actions"><button type="button" className="secondary" aria-label={`Upload ${item.skill}`} disabled={waiting} onClick={() => approve(item)}>Upload it anyway</button></div>}
    </article>
  );
}

function HistoryPanel({ part, busy }: { part: Part; busy: string }) {
  const { history, openVersion } = part;

  return (
    <details className="fold">
      <summary>History</summary>
      <div className="rows">
        {history.length === 0 ? <div className="empty"><strong>No backups yet</strong></div> : (
          <>
            {history.map((entry) => (
              <div className="row" key={entry.commit} title={entry.message}>
                <span className="row-text">
                  <strong>{time(entry.date)}</strong>
                  <small>{entry.changes.length === 0 ? "Categories, tags or presets" : entry.changes.map((change) => `${CHANGES[change.change]} ${change.skill}`).join(", ")}</small>
                </span>
                <button type="button" className="link-button" aria-label={`Restore from ${time(entry.date)}`} disabled={Boolean(busy)} onClick={() => openVersion(entry)}>Restore...</button>
              </div>
            ))}
          </>
        )}
      </div>
    </details>
  );
}

function VersionDialog({ part, busy }: { part: Part; busy: string }) {
  const { closeVersion, dialogError, restoreLibrary, restoreSkill, version } = part;
  if (!version) return null;
  const changed = version.skills.filter((item) => item.status !== "same");

  return (
    <Dialog
      label="Restore from backup"
      eyebrow="Restore"
      title={time(version.entry.date)}
      size="medium"
      closeOnBackdrop={!busy}
      onClose={closeVersion}
      closeLabel="Close restore"
      footer={<>
        <button type="button" className="secondary" onClick={closeVersion}>Close</button>
        <button type="button" className="primary" disabled={Boolean(busy) || changed.length === 0} onClick={restoreLibrary}>Restore all of them</button>
      </>}
    >
        <p>{changed.length === 0 ? "Your library already has every skill of this version." : "These skills are different or missing in your library. Skills that this version does not have are never deleted."}</p>
        {changed.length > 0 && (
          <div className="choices tall">
            {changed.map((item) => (
              <div className="row" key={item.skill}>
                <span className="row-text"><strong>{item.skill}</strong><small>{item.status === "missing" ? "Not in your library" : "Different in your library"}</small></span>
                <button type="button" className="link-button" aria-label={`Restore ${item.skill}`} disabled={Boolean(busy)} onClick={() => restoreSkill(item.skill)}>Restore</button>
              </div>
            ))}
          </div>
        )}
        {dialogError && <Alert>{dialogError}</Alert>}
    </Dialog>
  );
}
