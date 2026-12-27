import { formatBytes } from "../../utils/format";
import type { useCli } from "../../hooks/useCli";
import type { ViewProps } from "../../hooks/useUasm";
import { useTheme } from "../../hooks/useTheme";
import { CliCard } from "../CliCard";
import { Hint } from "../ui/Hint";
import { Segmented, Switch } from "../ui/controls";

export function SettingsView({ app, state, cli }: ViewProps & { cli: ReturnType<typeof useCli> }) {
  const { chooseStorage, createBackup, restoreBackup, setAutoConnect, setStartAtLogin, showFolder, startAtLogin } = app;
  const busy = Boolean(app.busy);
  const { setTheme, theme } = useTheme();

  return (
    <div className="stack narrow">
      <section className="panel">
        <div className="panel-heading"><h2>Library</h2><Hint label="the library">UASM stores the managed skill library, the folders of connected agents and local backups in this location.</Hint></div>
        <div className="rows">
          <div className="row"><span className="row-text"><strong>{state.storagePath}</strong><small>{formatBytes(state.storageSizeBytes)} used</small></span><button type="button" className="secondary" onClick={chooseStorage} disabled={busy}>Move library...</button></div>
          {state.skillsPath && <div className="row"><span className="row-text"><strong>Installed skills</strong><small>{state.skillsPath}</small></span><button type="button" className="secondary" onClick={() => showFolder(state.skillsPath!)}>Show folder</button></div>}
          <div className="row"><span className="row-text"><strong>Downloads under review</strong><small>{state.downloadsPath}</small></span><Hint label="downloads under review">A download stays here until you install its skills. It is deleted when you preview something else and when UASM starts.</Hint></div>
        </div>
      </section>
      <section className="panel">
        <div className="panel-heading"><h2>General</h2></div>
        <div className="rows">
          <div className="row">
            <span className="row-text"><strong>Appearance</strong></span>
            <Segmented label="Appearance" value={theme} onChange={setTheme} options={[{ value: "system", label: "System" }, { value: "light", label: "Light" }, { value: "dark", label: "Dark" }]} />
          </div>
          <div className="row">
            <span className="row-text"><strong>Connect agents automatically</strong><small>Includes agents you install later.</small></span>
            <Hint label="automatic connection">UASM connects every installed agent to the global directory and moves skills from the shared <code>~/.agents/skills</code> folder into the library. Originals are kept in Backups. Agents you disconnect stay disconnected.</Hint>
            <Switch label="Connect agents automatically" checked={state.autoConnect} disabled={busy} onChange={setAutoConnect} />
          </div>
          <div className="row">
            <span className="row-text"><strong>Start at sign-in</strong><small>{startAtLogin === null ? "Available in the installed version." : "Runs hidden in the tray."}</small></span>
            <Switch label="Start at sign-in" checked={startAtLogin ?? false} disabled={busy || startAtLogin === null} onChange={setStartAtLogin} />
          </div>
        </div>
      </section>
      <section className="panel">
        <div className="panel-heading"><h2>Backup and restore</h2></div>
        <div className="rows">
          <div className="row"><span className="row-text"><strong>Back up skills</strong></span><button type="button" className="secondary" onClick={createBackup} disabled={busy}>Create backup</button></div>
          <div className="row"><span className="row-text"><strong>Restore skills</strong><small>Adds missing skills only.</small></span><button type="button" className="secondary" onClick={restoreBackup} disabled={busy}>Restore...</button></div>
        </div>
      </section>
      <CliCard part={cli} app={app} state={state} />
    </div>
  );
}
