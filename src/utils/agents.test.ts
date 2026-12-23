import { describe, expect, it } from "vitest";
import type { Agent, McpConfiguration } from "../types";
import { agentOptions, isLeftoverConfig, pickDetectedAgent, undetectedReason } from "./agents";

const agent = (id: string, detected: boolean) => ({ id, detected }) as Agent;

describe("pickDetectedAgent", () => {
  const agents = [agent("codex", false), agent("claude", true), agent("cursor", true)];

  it("uses the first preference that is detected", () => {
    expect(pickDetectedAgent(agents, [undefined, "cursor", "claude"])).toBe("cursor");
  });

  it("skips preferred agents that are not detected", () => {
    expect(pickDetectedAgent(agents, ["codex", null])).toBe("claude");
    expect(pickDetectedAgent([agent("codex", false)], ["codex"])).toBe("");
  });
});

describe("agentOptions", () => {
  it("lists detected agents and keeps the saved choice", () => {
    const agents = [agent("codex", false), agent("claude", true), agent("goose", false)];
    expect(agentOptions(agents).map(({ id }) => id)).toEqual(["claude"]);
    expect(agentOptions(agents, "codex").map(({ id }) => id)).toEqual(["codex", "claude"]);
  });
});

describe("undetectedReason", () => {
  it("explains leftovers and the user's own choice", () => {
    const leftover = { ...agent("codex", false), leftoverConfig: true, configPath: "~/.codex" };
    expect(undetectedReason(leftover)).toContain("~/.codex");
    expect(undetectedReason({ ...leftover, presence: "hidden" })).toBe("Hidden by you");
    expect(undetectedReason(agent("goose", false))).toBe("No program or extension found");
  });
});

describe("isLeftoverConfig", () => {
  it("matches only automatic configurations of agents that are not installed", () => {
    const agents = [{ ...agent("codex", false), name: "OpenAI Codex" }, { ...agent("claude", true), name: "Claude Code" }];
    const leftover = (label: string, custom = false) => isLeftoverConfig({ label, custom } as McpConfiguration, agents);
    expect(leftover("OpenAI Codex")).toBe(true);
    expect(leftover("OpenAI Codex", true)).toBe(false);
    expect(leftover("Claude Code settings")).toBe(false);
    expect(leftover("Claude Desktop")).toBe(false);
  });
});
