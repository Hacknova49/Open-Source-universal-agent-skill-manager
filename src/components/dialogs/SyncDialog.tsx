import type { ViewProps } from "../../hooks/useUasm";

export function SyncDialog({ app }: ViewProps) {
  const {
    busy,
    detectedAgents,
    runSync,
    selectedAgents,
    selectedSkill,
    setSelectedAgents,
    setSelectedSkill,
    setSyncMode,
    syncMode,
  } = app;
  if (!selectedSkill) return null;

  return (
    <div className="overlay" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) setSelectedSkill(null); }}>
      <section className="dialog" role="dialog" aria-modal="true">
        <div className="dialog-head"><div><p className="eyebrow">SYNCHRONIZE</p><h2>{selectedSkill.name}</h2></div><button onClick={() => setSelectedSkill(null)}>×</button></div>
        <p>Select the coding agents that should receive this skill. Agents connected to the global directory already have it.</p>
        <div className="dialog-agents">
          {detectedAgents.map((agent) => (
            <label key={agent.id} className={agent.usesGlobalDirectory ? "disabled" : ""}>
              <input
                type="checkbox"
                checked={selectedAgents.includes(agent.id)}
                disabled={agent.usesGlobalDirectory}
                onChange={(event) => setSelectedAgents((current) => event.target.checked ? [...current, agent.id] : current.filter((id) => id !== agent.id))}
              />
              <span><strong>{agent.name}</strong><small>{agent.connected ? "Connected to the global directory: gets every skill automatically" : agent.usesGlobalDirectory ? "Set to the global directory but not connected; connect it in Agents" : agent.skillPath || "No directory configured"}</small></span>
            </label>
          ))}
        </div>
        <div className="mode">
          <button className={syncMode === "copy" ? "active" : ""} onClick={() => setSyncMode("copy")}><strong>Managed copy</strong><small>Independent, safe copy</small></button>
          <button className={syncMode === "link" ? "active" : ""} onClick={() => setSyncMode("link")}><strong>Directory symbolic link</strong><small>May require Windows Developer Mode</small></button>
        </div>
        <div className="dialog-actions"><button className="secondary" onClick={() => setSelectedSkill(null)}>Cancel</button><button className="primary" onClick={runSync} disabled={busy !== "" || selectedAgents.length === 0}>Sync skill</button></div>
      </section>
    </div>
  );
}
