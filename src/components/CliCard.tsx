import type { useCli } from "../hooks/useCli";
import type { Uasm } from "../hooks/useUasm";
import type { AppState } from "../types";
import type { CliStatus } from "../types/cli";

const skillStates: Record<CliStatus["skill"], string> = {
  missing: "Not added",
  current: "Added",
  outdated: "Needs an update",
  other: "You have another skill named manage-skills",
  unavailable: "No library",
};

type Props = { part: ReturnType<typeof useCli>; app: Uasm; state: AppState };

export function CliCard({ part, app, state }: Props) {
  const { status, copyPath, addSkill } = part;
  const canAdd = status?.exists && (status.skill === "missing" || status.skill === "outdated");

  return (
    <section className="panel settings-card">
      <div className="panel-heading"><h2>Command-line tool</h2></div>
      <div className="settings-body">
        <p>Lets coding agents and scripts find, install and switch skills through UASM, with the same inspection as here.</p>
        {status && !status.exists && <p>The command-line tool is missing from this copy of UASM.</p>}
        {status?.exists && <>
          <div className="settings-path">{status.path}</div>
          <button className="secondary wide" aria-label="Copy the path of the command-line tool" onClick={copyPath}>Copy path</button>
          <div className="storage-summary">Skill for agents <strong>{skillStates[status.skill]}</strong></div>
        </>}
        {canAdd && (
          <button className="primary wide" onClick={addSkill} disabled={Boolean(app.busy) || !state.initialized}>
            {status?.skill === "outdated" ? "Update the skill for my agents" : "Add the skill for my agents"}
          </button>
        )}
      </div>
    </section>
  );
}
