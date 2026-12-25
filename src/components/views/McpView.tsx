import type { ViewProps } from "../../hooks/useUasm";
import { Hint } from "../ui/Hint";
import { Alert } from "../ui/controls";

export function McpView({ app }: ViewProps) {
  const {
    addMcpServer,
    editMcpServer,
    editingMcpName,
    forgetMcpConfig,
    leftoverMcp,
    mcpArgs,
    mcpCommand,
    mcpConfigurations,
    mcpName,
    mcpSecretKey,
    mcpSecrets,
    mcpVariable,
    registerMcpConfig,
    removeMcpCredential,
    removeMcpServer,
    selectedMcpPath,
    setMcpArgs,
    setMcpCommand,
    setMcpName,
    setMcpSecrets,
    setMcpVariables,
    setSelectedMcpPath,
    setShowLeftoverMcp,
    showLeftoverMcp,
    stopEditingMcpServer,
    storeMcpCredential,
    updateMcpServer,
    visibleMcp,
  } = app;
  const selected = mcpConfigurations.find((config) => config.path === selectedMcpPath);

  return (
    <div className="split">
      <section className="panel">
        <div className="panel-heading"><h2>Files</h2><Hint label="configuration files">UASM detects known JSON and TOML MCP configurations. Edits create a local backup. Only the five newest are kept, because they can contain secrets. UASM does not test connections or display stored environment-variable values.</Hint><button type="button" className="link-button" onClick={registerMcpConfig}>Register...</button></div>
        {visibleMcp.length === 0 ? <div className="empty rows"><strong>No MCP configurations found</strong><p>Register an existing JSON or TOML configuration file to manage it.</p></div> : (
          <div className="source-list">
            {visibleMcp.map((config) => (
              <button type="button" className={selectedMcpPath === config.path ? "row selected" : "row"} aria-pressed={selectedMcpPath === config.path} key={config.path} onClick={() => { setSelectedMcpPath(config.path); if (editingMcpName) stopEditingMcpServer(); }}>
                <span className="row-text"><strong>{config.label}</strong></span>
                <span className="value">{config.servers.length}</span>
                {config.error && <span className="tag risk-medium">Read error</span>}
                
              </button>
            ))}
          </div>
        )}
        {leftoverMcp.length > 0 && (
          <button type="button" className="link-button" onClick={() => { setShowLeftoverMcp(!showLeftoverMcp); stopEditingMcpServer(); }}>
            {showLeftoverMcp ? "Hide" : "Show"} {leftoverMcp.length} from agents that aren't installed
          </button>
        )}
      </section>
      {selectedMcpPath && (
        <div className="stack">
          <section className="panel">
            <div className="panel-heading"><h2>Servers</h2>{selected?.custom && <button type="button" className="link-button danger" onClick={() => forgetMcpConfig(selected)}>Forget this config</button>}</div>
            <div className="rows">
              <p className="row value footnote">{selectedMcpPath}</p>
              {selected?.error && <div className="group"><Alert>{selected.error}</Alert></div>}
              {(selected?.servers ?? []).map((name) => {
                const detail = selected?.serverDetails.find((server) => server.name === name);
                const key = mcpSecretKey(name);
                return (
                  <div className="server" key={name}>
                    <div className="server-head">
                      <strong>{name}</strong>
                      {detail?.duplicate && <span className="tag risk-medium" title="Another registered configuration has a server with this name">Duplicate name</span>}
                      {detail?.remote && <span className="tag">Remote</span>}
                      {!detail?.remote && <button type="button" className="secondary" aria-label={`Edit ${name}`} onClick={() => editMcpServer(name, detail?.command ?? "", detail?.args ?? [])}>Edit</button>}
                      <button type="button" className="link-button danger" aria-label={`Remove ${name}`} onClick={() => removeMcpServer(name)}>Remove</button>
                    </div>
                    <details className="more"><summary>Details and credential</summary>
                    <dl className="facts">
                      <div><dt>Status</dt><dd>{detail?.status || "Configured · connection not verified"}</dd></div>
                      {detail?.remote && <div><dt>Connection</dt><dd>Connects to a URL; change it in the configuration file</dd></div>}
                      <div><dt>Compatible agents</dt><dd>{detail?.compatibleAgents.length ? detail.compatibleAgents.join(", ") : "Not inferred"}</dd></div>
                      <div><dt>Permissions</dt><dd>{detail?.permissions.length ? detail.permissions.join("; ") : "No explicit permission policy"}</dd></div>
                      <div><dt>Tools</dt><dd>{detail?.tools.length ? detail.tools.join(", ") : "Not inspected"}</dd></div>
                      <div><dt>Credential</dt><dd>{!detail?.credentialStored ? "Not stored" : detail.credentialVariable ? `Passed to the server as ${detail.credentialVariable}` : "Stored, but not passed to the server; save it again with a variable name"}</dd></div>
                    </dl>
                    {(!detail?.remote || detail.credentialStored) && (
                      <div className="form-line">
                        {!detail?.remote && <>
                          <input value={mcpVariable(name)} onChange={(event) => setMcpVariables((current) => ({ ...current, [key]: event.target.value }))} placeholder="Variable, e.g. API_KEY" aria-label={`Environment variable for ${name}`} />
                          <input type="password" value={mcpSecrets[key] ?? ""} onChange={(event) => setMcpSecrets((current) => ({ ...current, [key]: event.target.value }))} placeholder="Secret value" aria-label={`Credential for ${name}`} />
                          <button type="button" className="secondary" onClick={() => storeMcpCredential(name)} disabled={!mcpSecrets[key] || !mcpVariable(name).trim()}>Store</button>
                        </>}
                        {detail?.credentialStored && <button type="button" className="link-button danger" onClick={() => removeMcpCredential(name)}>Remove credential</button>}
                      </div>
                    )}
                    </details>
                  </div>
                );
              })}
            </div>
          </section>
          <details className="fold" open={Boolean(editingMcpName)} key={editingMcpName}>
            <summary>{editingMcpName ? `Edit ${editingMcpName}` : "Add a server"}</summary>
            <div className="rows">
              <div className="group">
                {!editingMcpName && <input aria-label="Server name" value={mcpName} onChange={(event) => setMcpName(event.target.value)} placeholder="Server name" />}
                <input aria-label="Command" value={mcpCommand} onChange={(event) => setMcpCommand(event.target.value)} placeholder="Executable command (e.g. npx)" />
                <textarea aria-label="Arguments, one per line" value={mcpArgs} onChange={(event) => setMcpArgs(event.target.value)} placeholder="Arguments, one per line" rows={3} />
                
                <div className="form-line">
                  <button type="button" className="primary" onClick={editingMcpName ? updateMcpServer : addMcpServer} disabled={!mcpCommand.trim() || (!editingMcpName && !mcpName.trim())}>{editingMcpName ? "Save changes" : "Add server"}</button>
                  {editingMcpName && <button type="button" className="secondary" onClick={stopEditingMcpServer}>Cancel edit</button>}
                  <Hint label="secrets">To pass a secret, add the server first, then store its credential above. UASM keeps the secret in Windows Credential Manager and starts the server itself to pass it on, so UASM must stay installed. Existing environment settings are preserved when editing a server.</Hint>
                </div>
              </div>
            </div>
          </details>
        </div>
      )}
    </div>
  );
}
