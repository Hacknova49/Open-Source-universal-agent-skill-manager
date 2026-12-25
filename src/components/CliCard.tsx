import type { useCli } from "../hooks/useCli";
import type { Uasm } from "../hooks/useUasm";
import type { AppState } from "../types";
import type { CliStatus } from "../types/cli";
import { Hint } from "./ui/Hint";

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
    <section className="panel">
      <div className="panel-heading"><h2>Command-line tool</h2><Hint label="the command-line tool">Lets coding agents and scripts find, install and switch skills through UASM, with the same inspection as here.</Hint></div>
      <div className="rows">
        {status && !status.exists && <p className="row warning-text">The command-line tool is missing from this copy of UASM.</p>}
        {status?.exists && <>
          <div className="row" title={status.path}><span className="row-text">Path</span><button type="button" className="secondary" aria-label="Copy the path of the command-line tool" onClick={copyPath}>Copy path</button></div>
          <div className="row">
            <span className="row-text">Skill for agents</span>
            <span className="value">{skillStates[status.skill]}</span>
            {canAdd && (
              <button type="button" className="secondary" onClick={addSkill} disabled={Boolean(app.busy) || !state.initialized}>
                {status.skill === "outdated" ? "Update the skill for my agents" : "Add the skill for my agents"}
              </button>
            )}
          </div>
        </>}
      </div>
    </section>
  );
}
