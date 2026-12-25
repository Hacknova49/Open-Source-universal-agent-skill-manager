import { formatBytes } from "../../utils/format";
import type { ViewProps } from "../../hooks/useUasm";

export function SettingsView({ app, state }: ViewProps) {
  const { busy, chooseStorage, createBackup, restoreBackup } = app;

  return (
    <div className="settings-grid">
      <section className="panel settings-card">
        <div className="panel-heading"><h2>Central storage</h2></div>
        <div className="settings-body">
          <p>UASM stores the managed skill library and local backups in this location.</p>
          <div className="settings-path">{state.storagePath}</div>
          <div className="storage-summary">Storage used <strong>{formatBytes(state.storageSizeBytes)}</strong></div>
          <button className="secondary wide" onClick={chooseStorage}>Move library to another directory</button>
        </div>
      </section>
      <section className="panel settings-card">
        <div className="panel-heading"><h2>Backup and restore</h2></div>
        <div className="settings-body">
          <p>Backups contain copies of managed skill folders. Restore adds missing skills and leaves existing folders unchanged.</p>
          <button className="primary wide" onClick={createBackup} disabled={Boolean(busy)}>Create skill backup</button>
          <button className="secondary wide" onClick={restoreBackup} disabled={Boolean(busy)}>Restore from backup folder</button>
        </div>
      </section>
    </div>
  );
}
