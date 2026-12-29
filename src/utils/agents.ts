import type { Agent, McpConfiguration } from "../types";

/**
 * Returns the first preferred agent that is detected, or else any detected agent.
 * The launcher lists only detected agents, so it must never select another one.
 */
export function pickDetectedAgent(agents: Agent[], preferredIds: (string | null | undefined)[]) {
  const detected = agents.filter((agent) => agent.detected);
  const preferred = preferredIds.find((id) => detected.some((agent) => agent.id === id));
  return preferred ?? detected[0]?.id ?? "";
}

/** Agents to offer in a list: the detected ones, and the saved choice even if it is gone. */
export function agentOptions(agents: Agent[], selectedId?: string) {
  return agents.filter((agent) => agent.detected || agent.id === selectedId);
}

export function undetectedReason(agent: Agent) {
  if (agent.custom) return "Its skill directory is missing";
  if (agent.presence === "hidden") return "Hidden by you";
  if (agent.leftoverConfig) return `Only a leftover settings folder was found: ${agent.configPath}`;
  return "No program or extension found";
}

/** Whether an automatically found MCP file belongs to an agent that is not installed. */
export function isLeftoverConfig(config: McpConfiguration, agents: Agent[]) {
  return !config.custom && agents.some((agent) => !agent.custom && !agent.detected && config.label.startsWith(agent.name));
}

/** How much of a set of skills is active: all of it, a part, or nothing. */
export function shareActive(skillIds: string[], active: Set<string>): "on" | "some" | "off" {
  const count = skillIds.filter((id) => active.has(id)).length;
  return count === 0 ? "off" : count === skillIds.length ? "on" : "some";
}
