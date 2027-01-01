// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { Picker } from "./Picker";
import type { PickerItem, PickerState } from "./types";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
const listeners = vi.hoisted(() => new Map<string, () => void>());
vi.mock("@tauri-apps/api/event", () => ({
  listen: async (name: string, handler: () => void) => {
    listeners.set(name, handler);
    return () => {};
  },
}));

const item = (name: string, more: Partial<PickerItem> = {}): PickerItem => ({ target: name, name, detail: "", group: false, active: true, ...more });
let state: PickerState;

beforeEach(() => {
  state = {
    agentName: "Claude Code",
    recognized: true,
    items: [item("Web", { target: "group:1", group: true, detail: "code-review" }), item("code-review"), item("pdf", { active: false })],
  };
  invoke.mockReset();
  invoke.mockImplementation(async (command: string) => (command === "get_picker" ? state : undefined));
});
afterEach(cleanup);

const calls = (command: string) => invoke.mock.calls.filter(([name]) => name === command).map(([, args]) => args);
const names = () => screen.getAllByRole("option").map((option) => option.querySelector("strong")?.textContent);

it("types the skill whose name was searched, not a held Enter", async () => {
  render(<Picker />);
  await screen.findByText("pdf");
  const input = screen.getByRole("combobox");
  fireEvent.change(input, { target: { value: "rev" } });
  // The group only mentions it in its list of skills.
  expect(names()).toEqual(["code-review", "Web"]);
  fireEvent.keyDown(input, { key: "Enter", repeat: true });
  expect(calls("pick_skill")).toEqual([]);
  fireEvent.keyDown(input, { key: "Enter" });
  fireEvent.keyDown(input, { key: "Enter" });
  await waitFor(() => expect(calls("pick_skill")).toEqual([{ target: "code-review" }]));
});

it("explains why an inactive skill cannot be typed", async () => {
  render(<Picker />);
  fireEvent.click(await screen.findByText("pdf"));
  expect(await screen.findByText(/not active in Claude Code/)).toBeTruthy();
  expect(calls("pick_skill")).toEqual([]);
});

it("starts anew each time it opens, and closes with Escape", async () => {
  render(<Picker />);
  await screen.findByText("pdf");
  const input = screen.getByRole<HTMLInputElement>("combobox");
  fireEvent.change(input, { target: { value: "rev" } });
  state = { agentName: "OpenAI Codex", recognized: false, items: [item("other")] };
  act(() => listeners.get("uasm://picker-open")!());
  expect(await screen.findByText("OpenAI Codex (default agent)")).toBeTruthy();
  expect(input.value).toBe("");
  expect(names()).toEqual(["other"]);
  fireEvent.keyDown(input, { key: "Escape" });
  await waitFor(() => expect(calls("close_picker").length).toBe(1));
});

it("remembers Enter while the list is still loading", async () => {
  let finish = (_: PickerState) => {};
  invoke.mockImplementation((command: string) => (command === "get_picker" ? new Promise((resolve) => { finish = resolve; }) : Promise.resolve()));
  render(<Picker />);
  const input = screen.getByRole("combobox");
  fireEvent.change(input, { target: { value: "code" } });
  fireEvent.keyDown(input, { key: "Enter" });
  expect(calls("pick_skill")).toEqual([]);
  await act(async () => finish(state));
  await waitFor(() => expect(calls("pick_skill")).toEqual([{ target: "code-review" }]));
});
