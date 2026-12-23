import { describe, expect, it } from "vitest";
import { changedArgs, parseArgs } from "./mcp";

describe("MCP arguments", () => {
  it("reads one argument per line", () => {
    expect(parseArgs("-y\r\n server \n\n")).toEqual(["-y", "server"]);
  });

  it("leaves unedited arguments alone and can clear them", () => {
    expect(changedArgs("-y\nserver", "-y\nserver")).toBeNull();
    expect(changedArgs("-y", "-y\nserver")).toEqual(["-y"]);
    expect(changedArgs("", "-y")).toEqual([]);
  });
});
