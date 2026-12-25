import type { CSSProperties } from "react";
import { Monogram } from "./controls";

const FILES = import.meta.glob<string>("../../assets/agents/*.svg", { eager: true, query: "?url", import: "default" });
const file = (name: string) => FILES[`../../assets/agents/${name}.svg`];

/** The agent's own logo, or its first letter when there is none, such as for agents the user added. */
export function AgentLogo({ agent }: { agent: { id: string; name: string } }) {
  const colour = file(agent.id);
  const mono = file(`${agent.id}.mono`);
  if (!colour && !mono) return <Monogram name={agent.name} />;
  return (
    <span className="agent-logo" aria-hidden="true">
      {colour ? <img src={colour} alt="" draggable={false} /> : <i style={{ "--logo": `url("${mono}")` } as CSSProperties} />}
    </span>
  );
}
