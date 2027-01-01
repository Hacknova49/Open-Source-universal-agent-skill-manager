import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Search } from "lucide-react";
import "./styles/index.css";
import { Alert, Spinner, StateDot } from "./components/ui/controls";
import { useTheme } from "./hooks/useTheme";
import type { PickerItem, PickerState } from "./types";

/** The small window over an agent's chat: type part of a name, press Enter, and the command is typed there. */
export function Picker() {
  useTheme();
  const [state, setState] = useState<PickerState | null>(null);
  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState(0);
  const [error, setError] = useState("");
  const input = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const typing = useRef(false);
  /** Enter was pressed before the list was there. */
  const [waiting, setWaiting] = useState(false);

  useEffect(() => {
    // Only the answer for the latest opening counts: it depends on the app the user is in.
    let latest = 0;
    const load = () => {
      const current = ++latest;
      typing.current = false;
      setState(null);
      setQuery("");
      setSelected(0);
      setError("");
      setWaiting(false);
      input.current?.focus();
      invoke<PickerState>("get_picker")
        .then((loaded) => { if (current === latest) setState(loaded); })
        .catch((reason) => { if (current === latest) setError(String(reason)); });
    };
    const focus = () => input.current?.focus();
    const opened = listen("uasm://picker-open", load);
    opened.catch((reason) => setError(String(reason)));
    window.addEventListener("focus", focus);
    load();
    return () => {
      latest = -1;
      window.removeEventListener("focus", focus);
      opened.then((stop) => stop()).catch(() => {});
    };
  }, []);

  useEffect(() => {
    list.current?.querySelector(".selected")?.scrollIntoView?.({ block: "nearest" });
  }, [selected]);

  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const matches = (state?.items ?? []).filter((item) => words.every((word) => `${item.name} ${item.detail}`.toLowerCase().includes(word)));
  // A match in the name is what the user most likely means.
  const inName = (item: PickerItem) => words.every((word) => item.name.toLowerCase().includes(word));
  const shown = [...matches].sort((a, b) => Number(b.active) - Number(a.active) || Number(inName(b)) - Number(inName(a))).slice(0, 50);
  const active = Math.min(selected, shown.length - 1);

  async function choose(item: PickerItem | undefined) {
    if (!item || typing.current) return;
    if (!item.active) {
      setError(`"${item.name}" is not active in ${state?.agentName}. Turn it on in UASM first.`);
      return;
    }
    typing.current = true;
    setError("");
    try {
      await invoke("pick_skill", { target: item.target });
    } catch (reason) {
      setError(String(reason));
    } finally {
      typing.current = false;
    }
  }

  useEffect(() => {
    if (!waiting || !state) return;
    setWaiting(false);
    choose(shown[active]);
  }, [waiting, state]);

  return (
    <main className="picker spotlight">
      <div className="spotlight-search">
        <Search aria-hidden />
        <input
          ref={input}
          autoFocus
          role="combobox"
          aria-expanded="true"
          aria-controls="picker-results"
          aria-activedescendant={shown[active] ? `pick-${active}` : undefined}
          aria-label="Search skills and groups"
          placeholder="Type a skill into the chat"
          value={query}
          onChange={(event) => { setQuery(event.target.value); setSelected(0); setError(""); setWaiting(false); }}
          onKeyDown={(event) => {
            if (event.nativeEvent.isComposing) return;
            if (event.key === "Enter") { if (event.repeat) return event.preventDefault(); if (state) choose(shown[active]); else setWaiting(true); }
            else if (event.key === "ArrowDown") setSelected(Math.min(active + 1, shown.length - 1));
            else if (event.key === "ArrowUp") setSelected(Math.max(active - 1, 0));
            else if (event.key === "Escape") { if (!event.repeat) invoke("close_picker").catch((reason) => setError(String(reason))); }
            else if (event.key !== "Tab") return;
            event.preventDefault();
          }}
        />
      </div>
      {error && <div className="group"><Alert>{error}</Alert></div>}
      <div className="spotlight-results" id="picker-results" role="listbox" aria-label="Skills and groups" ref={list}>
        {!state && !error && <div className="empty"><Spinner />{waiting ? "Typing it in a moment..." : "Loading skills..."}</div>}
        {state && shown.length === 0 && <div className="empty"><strong>{state.items.length === 0 ? "No skills in the library" : "Nothing found"}</strong></div>}
        {shown.map((item, index) => (
          <button type="button" key={item.target} id={`pick-${index}`} role="option" aria-selected={index === active} aria-disabled={!item.active} tabIndex={-1} className={index === active ? "spotlight-item selected" : "spotlight-item"} onClick={() => choose(item)}>
            <StateDot state={item.active ? "on" : "off"} />
            <span><strong>{item.name}</strong><small>{item.group ? `Group · ${item.detail}` : item.detail}</small></span>
          </button>
        ))}
      </div>
      <div className="spotlight-foot">
        <span><kbd>Enter</kbd> to type it</span><span><kbd>Esc</kbd> to close</span>
        {state && <span className="picker-agent">{state.recognized ? state.agentName : `${state.agentName} (default agent)`}</span>}
      </div>
    </main>
  );
}
