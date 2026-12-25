import type { ViewProps } from "../../hooks/useUasm";
import { AgentLogo } from "../ui/AgentLogo";
import { Alert, Switch } from "../ui/controls";

/** The first start, and the start after the library folder went missing. */
export function SetupView({ app, state }: ViewProps) {
  const {
    busy,
    chooseStorage,
    detectedAgents,
    error,
    retryStorage,
    setSetupAutoConnect,
    setSetupStartAtLogin,
    setupAutoConnect,
    setupStartAtLogin,
    startAtLogin,
  } = app;
  const waiting = Boolean(busy);

  return (
    <main className="setup">
      <section className="setup-card">
        <img className="logo" src="/logo.svg" alt="" draggable={false} />
        {state.missingStoragePath ? <>
          <h1>Your skill library can't be found</h1>
          <p>UASM expected it at <strong>{state.missingStoragePath}</strong>. If it is on an external or network drive, reconnect the drive and try again. If the folder was moved, choose its new location.</p>
          <button type="button" className="primary wide" onClick={retryStorage} disabled={waiting}>{busy || "Try again"}</button>
          <button type="button" className="secondary wide" onClick={chooseStorage} disabled={waiting}>Choose another folder</button>
        </> : <>
          <h1>Choose where to keep your skills</h1>
          <p>UASM collects your agents' skills in one folder and keeps every agent in step.</p>
          {detectedAgents.length > 0
            ? <div className="found" role="group" aria-label="Agents found on this computer">{detectedAgents.map((agent) => <span key={agent.id} role="img" aria-label={agent.name} title={agent.name}><AgentLogo agent={agent} /></span>)}</div>
            : <p>No coding agents found yet.</p>}
          <div className="rows">
            <div className="row">
              <span className="row-text"><strong>Connect my agents automatically</strong><small>Their skill folders become links to this folder. Originals are kept in Backups.</small></span>
              <Switch label="Connect my agents automatically" checked={setupAutoConnect} onChange={setSetupAutoConnect} />
            </div>
            {startAtLogin !== null && (
              <div className="row">
                <span className="row-text"><strong>Start UASM when I sign in</strong><small>Runs hidden in the tray.</small></span>
                <Switch label="Start UASM when I sign in" checked={setupStartAtLogin} onChange={setSetupStartAtLogin} />
              </div>
            )}
          </div>
          <button type="button" className="primary wide" onClick={chooseStorage} disabled={waiting}>{busy || "Choose library folder"}</button>
        </>}
        {error && <Alert>{error}</Alert>}
      </section>
    </main>
  );
}
