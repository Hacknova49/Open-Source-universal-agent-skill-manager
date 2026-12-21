import { describe, expect, it } from "vitest";
import { exportFileName, formatBytes } from "./format";

describe("formatBytes", () => {
  it("keeps small values in bytes", () => {
    expect(formatBytes(512)).toBe("512 B");
  });

  it("switches units at 1024", () => {
    expect(formatBytes(1024)).toContain("KB");
    expect(formatBytes(1024 * 1024)).toContain("MB");
  });
});

describe("exportFileName", () => {
  it("replaces characters Windows forbids", () => {
    expect(exportFileName(["a/b:c"])).toBe("a-b-c.zip");
  });

  it("names collections by count", () => {
    expect(exportFileName(["a", "b"])).toBe("2-skills.zip");
  });
});
