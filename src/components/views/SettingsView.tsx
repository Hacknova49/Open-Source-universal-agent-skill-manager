import { formatBytes } from "../../utils/format";
import type { useCli } from "../../hooks/useCli";
import type { ViewProps } from "../../hooks/useUasm";
import { CliCard } from "../CliCard";

export function SettingsView({ app, state, cli }: ViewProps & { cli: ReturnType<typeof useCli> }) {
  const { busy, chooseStorage, createBackup, restoreBackup, setAutoConnect, setStartAtLogin, startAtLogin } = app;

  return (
    <div className="settings-grid">
      <section className="panel settings-card">
        <div className="panel-heading"><h2>Central storage</h2></div>
        <div className="settings-body">
          <p>UASM stores the managed skill library, the folders of connected agents and local backups in this location.</p>
          <div className="settings-path">{state.storagePath}</div>
          <div className="storage-summary">Storage used <strong>{formatBytes(state.storageSizeBytes)}</strong></div>
          <button className="secondary wide" onClick={chooseStorage}>Move library to another directory</button>
        </div>
      </section>
      <section className="panel settings-card">
        <div className="panel-heading"><h2>Automatic connection</h2></div>
        <div className="settings-body">
          <p>UASM connects every installed agent to the global directory, also agents you install later, and moves skills from the shared <code>~/.agents/skills</code> folder into the library. Originals are kept in Backups. Agents you disconnect stay disconnected.</p>
          <div className="storage-summary">Status <strong>{state.autoConnect ? "On" : "Off"}</strong></div>
          <button className={state.autoConnect ? "secondary wide" : "primary wide"} onClick={() => setAutoConnect(!state.autoConnect)} disabled={Boolean(busy)}>{state.autoConnect ? "Turn off" : "Turn on and connect all agents"}</button>
        </div>
      </section>
      <section className="panel settings-card">
        <div className="panel-heading"><h2>Start at sign-in</h2></div>
        <div className="settings-body">
          <p>Agents are only kept in step while UASM runs. It can start hidden in the tray when you sign in to your computer.</p>
          {startAtLogin === null ? <p>Available in the installed version of UASM.</p> : <>
            <div className="storage-summary">Status <strong>{startAtLogin ? "On" : "Off"}</strong></div>
            <button className={startAtLogin ? "secondary wide" : "primary wide"} onClick={() => setStartAtLogin(!startAtLogin)} disabled={Boolean(busy)}>{startAtLogin ? "Do not start at sign-in" : "Start at sign-in"}</button>
          </>}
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
      <CliCard part={cli} app={app} state={state} />
    </div>
  );
}
