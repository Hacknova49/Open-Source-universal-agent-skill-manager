import type { ViewProps } from "../../hooks/useUasm";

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

  return (
    <div className="mcp-layout">
      <section className="panel mcp-panel">
        <div className="panel-heading"><h2>Configuration files</h2><button onClick={registerMcpConfig}>+ Register config</button></div>
        <p className="security-intro">UASM detects known JSON and TOML MCP configurations. Edits create a local backup. Only the five newest are kept, because they can contain secrets. UASM does not test connections or display stored environment-variable values.</p>
        {visibleMcp.length === 0 ? <div className="empty"><strong>No MCP configurations found</strong><p>Register an existing JSON or TOML configuration file to manage it.</p></div> : (
          <div className="mcp-configs">
            {visibleMcp.map((config) => (
              <button className={selectedMcpPath === config.path ? "mcp-config selected" : "mcp-config"} key={config.path} onClick={() => { setSelectedMcpPath(config.path); if (editingMcpName) stopEditingMcpServer(); }}>
                <span><strong>{config.label}</strong><small>{config.servers.length} configured server(s)</small></span>
                {config.error && <span className="tag risk-medium">Read error</span>}
                {config.custom && <span className="tag">Custom</span>}
              </button>
            ))}
          </div>
        )}
        {leftoverMcp.length > 0 && (
          <button className="text-button leftover-toggle" onClick={() => { setShowLeftoverMcp(!showLeftoverMcp); stopEditingMcpServer(); }}>
            {showLeftoverMcp ? "Hide" : "Show"} {leftoverMcp.length} from agents that aren't installed
          </button>
        )}
      </section>
      {selectedMcpPath && (
        <section className="panel mcp-panel">
          <div className="panel-heading"><h2>Servers</h2></div>
          <div className="mcp-path">{selectedMcpPath}</div>
          {mcpConfigurations.find((config) => config.path === selectedMcpPath)?.error && <div className="alert inline">{mcpConfigurations.find((config) => config.path === selectedMcpPath)?.error}</div>}
          <div className="mcp-server-list">
            {(mcpConfigurations.find((config) => config.path === selectedMcpPath)?.servers ?? []).map((name) => (
              (() => {
                const detail = mcpConfigurations.find((config) => config.path === selectedMcpPath)?.serverDetails.find((server) => server.name === name);
                return (
                  <div className="mcp-server-row" key={name}>
                    <span>
                      <strong>{name}</strong>
                      <small>{detail?.status ?? "Configured · connection not verified"}</small>
                      {detail?.remote && <small>Connects to a URL; change it in the configuration file</small>}
                      {detail?.duplicate && <small className="mcp-warning">Duplicate server name found in registered configurations</small>}
                      {detail?.compatibleAgents.length ? <small>Compatible: {detail.compatibleAgents.join(", ")}</small> : <small>Compatible agents: not inferred</small>}
                      <small>Permissions: {detail?.permissions.join("; ") ?? "No explicit permission policy"}</small>
                      <small>Tools: {detail?.tools.length ? detail.tools.join(", ") : "Not inspected"}</small>
                      <small>Credential: {!detail?.credentialStored ? "Not stored" : detail.credentialVariable ? `Passed to the server as ${detail.credentialVariable}` : "Stored, but not passed to the server; save it again with a variable name"}</small>
                    </span>
                    {!detail?.remote && <>
                    <input
                      className="mcp-secret"
                      value={mcpVariable(name)}
                      onChange={(event) => setMcpVariables((current) => ({ ...current, [mcpSecretKey(name)]: event.target.value }))}
                      placeholder="Variable, e.g. API_KEY"
                      aria-label={`Environment variable for ${name}`}
                    />
                    <input
                      className="mcp-secret"
                      type="password"
                      value={mcpSecrets[mcpSecretKey(name)] ?? ""}
                      onChange={(event) => setMcpSecrets((current) => ({ ...current, [mcpSecretKey(name)]: event.target.value }))}
                      placeholder="Secret value"
                      aria-label={`Credential for ${name}`}
                    />
                    <button className="secondary" onClick={() => storeMcpCredential(name)} disabled={!mcpSecrets[mcpSecretKey(name)] || !mcpVariable(name).trim()}>Store</button>
                    </>}
                    {detail?.credentialStored && <button className="text-button" onClick={() => removeMcpCredential(name)}>Remove credential</button>}
                    {!detail?.remote && <button className="secondary" onClick={() => editMcpServer(name, detail?.command ?? "", detail?.args ?? [])}>Edit</button>}
                    <button className="text-button" onClick={() => removeMcpServer(name)}>Remove</button>
                  </div>
                );
              })()
            ))}
          </div>
          <div className="mcp-form">
            <h3>{editingMcpName ? `Edit ${editingMcpName}` : "Add a server"}</h3>
            {!editingMcpName && <input value={mcpName} onChange={(event) => setMcpName(event.target.value)} placeholder="Server name" />}
            <input value={mcpCommand} onChange={(event) => setMcpCommand(event.target.value)} placeholder="Executable command (e.g. npx)" />
            <textarea value={mcpArgs} onChange={(event) => setMcpArgs(event.target.value)} placeholder="Arguments, one per line" rows={3} />
            <p>To pass a secret, add the server first, then store its credential above. UASM keeps the secret in Windows Credential Manager and starts the server itself to pass it on, so UASM must stay installed. Existing environment settings are preserved when editing a server.</p>
            <div className="mcp-form-actions">
              <button className="primary" onClick={editingMcpName ? updateMcpServer : addMcpServer} disabled={!mcpCommand.trim() || (!editingMcpName && !mcpName.trim())}>{editingMcpName ? "Save changes" : "Add server"}</button>
              {editingMcpName && <button className="secondary" onClick={stopEditingMcpServer}>Cancel edit</button>}
            </div>
          </div>
          {mcpConfigurations.find((config) => config.path === selectedMcpPath)?.custom && <button className="text-button forget-mcp" onClick={() => forgetMcpConfig(mcpConfigurations.find((config) => config.path === selectedMcpPath)!)}>Forget this config</button>}
        </section>
      )}
    </div>
  );
}
