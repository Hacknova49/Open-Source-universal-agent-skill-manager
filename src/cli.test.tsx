// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { CliCard } from "./components/CliCard";
import { useCli } from "./hooks/useCli";
import type { Uasm } from "./hooks/useUasm";
import type { AppState } from "./types";
import type { CliStatus } from "./types/cli";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

const state: AppState = {
  initialized: true, storagePath: "C:\\library", skillsPath: "C:\\library\\Skills", downloadsPath: "C:\\data\\source-staging", missingStoragePath: null, storageSizeBytes: 0, autoConnect: false,
  agents: [], skills: [],
};
const missing: CliStatus = { path: "C:\\UASM\\uasm-cli.exe", exists: true, skill: "missing" };
const refresh = vi.fn(async () => {});
const setError = vi.fn();
const nothing = () => {};

function Card() {
  const part = useCli({ state, view: "settings", setBusy: nothing, setError, setStatusMessage: nothing, refresh });
  return <CliCard part={part} app={{ busy: "" } as Uasm} state={state} />;
}

beforeEach(() => {
  invoke.mockReset();
  refresh.mockClear();
  setError.mockClear();
});
afterEach(cleanup);

it("copies the path and adds the skill for agents", async () => {
  const writeText = vi.fn(async () => {});
  Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
  invoke.mockImplementation(async (command: string) => command === "install_cli_skill" ? { ...missing, skill: "current" } : missing);
  render(<Card />);
  fireEvent.click(await screen.findByLabelText("Copy the path of the command-line tool"));
  await waitFor(() => expect(writeText).toHaveBeenCalledWith(missing.path));
  fireEvent.click(screen.getByText("Add the skill for my agents"));
  expect(await screen.findByText("Added")).toBeTruthy();
  expect(screen.queryByText("Add the skill for my agents")).toBeNull();
  await waitFor(() => expect(refresh).toHaveBeenCalledTimes(1));
});

it("leaves a user's own skill with the same name alone", async () => {
  invoke.mockResolvedValue({ ...missing, skill: "other" });
  render(<Card />);
  expect(await screen.findByText("You have another skill named manage-skills")).toBeTruthy();
  expect(screen.queryByText("Add the skill for my agents")).toBeNull();
});
