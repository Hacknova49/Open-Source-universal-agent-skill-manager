import type { ViewProps } from "../../hooks/useUasm";
import { Dialog } from "../ui/Dialog";
import { AgentLogo } from "../ui/AgentLogo";
import { Segmented } from "../ui/controls";

export function SyncDialog({ app }: ViewProps) {
  const {
    busy,
    detectedAgents,
    runSync,
    selectedAgents,
    setSelectedAgents,
    setSyncMode,
    setSyncSkills,
    syncMode,
    syncSkills,
  } = app;
  if (syncSkills.length === 0) return null;
  const close = () => setSyncSkills([]);
  const several = syncSkills.length > 1;
  const name = several ? `${syncSkills.length} skills` : syncSkills[0].name;

  return (
    <Dialog
      label={`Synchronize ${name}`}
      eyebrow="Synchronize"
      title={name}
      onClose={close}
      footer={<>
        <button type="button" className="secondary" onClick={close}>Cancel</button>
        <button type="button" className="primary" onClick={runSync} disabled={busy !== "" || selectedAgents.length === 0}>{several ? "Sync skills" : "Sync skill"}</button>
      </>}
    >
      <p>Choose the agents that should get {several ? "these skills" : "this skill"}.</p>
      <div className="choices">
        {detectedAgents.map((agent) => (
          <label key={agent.id} className={agent.usesGlobalDirectory ? "disabled" : ""}>
            <input
              type="checkbox"
              checked={selectedAgents.includes(agent.id)}
              disabled={agent.usesGlobalDirectory}
              onChange={(event) => setSelectedAgents((current) => event.target.checked ? [...current, agent.id] : current.filter((id) => id !== agent.id))}
            />
            <AgentLogo agent={agent} />
            <span title={agent.skillPath ?? undefined}><strong>{agent.name}</strong>{agent.usesGlobalDirectory && <small>{agent.connected ? "Already has it" : "Connect it in Agents first"}</small>}</span>
          </label>
        ))}
      </div>
      <Segmented
        label="How to synchronize"
        value={syncMode}
        onChange={setSyncMode}
        options={[
          { value: "copy", label: <span>Managed copy<small>Independent, safe copy</small></span> },
          { value: "link", label: <span>Symbolic link<small>May need Developer Mode</small></span> },
        ]}
      />
    </Dialog>
  );
}
