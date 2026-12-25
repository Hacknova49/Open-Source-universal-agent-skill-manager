import { useEffect, useRef, useState } from "react";
import type { ViewProps } from "../../hooks/useUasm";
import type { View } from "../../types";

type Command = { id: string; label: string; hint: string; run: () => void };

/** Ctrl+K: opens a page, a skill, or an action by typing part of its name. */
export function CommandPalette({ app, state, views }: ViewProps & { views: { id: View; title: string }[] }) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState(0);
  const list = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const listener = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && !event.shiftKey && !event.altKey && event.key.toLowerCase() === "k") {
        event.preventDefault();
        setQuery("");
        setSelected(0);
        setOpen((shown) => !shown);
      }
    };
    window.addEventListener("keydown", listener);
    return () => window.removeEventListener("keydown", listener);
  }, []);

  useEffect(() => {
    list.current?.querySelector(".selected")?.scrollIntoView?.({ block: "nearest" });
  }, [selected]);

  if (!open) return null;

  const commands: Command[] = [
    ...views.map((view) => ({ id: `view-${view.id}`, label: view.title, hint: "Page", run: () => app.setView(view.id) })),
    { id: "sync", label: "Synchronize the global directory now", hint: "Action", run: app.syncGlobalDirectory },
    { id: "updates", label: "Check for skill updates", hint: "Action", run: app.checkSkillUpdates },
    { id: "import", label: "Import a skill folder", hint: "Action", run: app.importSkill },
    { id: "backup", label: "Create a skill backup", hint: "Action", run: app.createBackup },
    ...state.skills.map((skill) => ({
      id: `skill-${skill.id}`,
      label: skill.name,
      hint: ["Skill", skill.category, ...skill.tags].join(" · "),
      run: () => app.setMetadataSkill(skill),
    })),
  ];
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const shown = commands
    .filter((command) => words.every((word) => `${command.label} ${command.hint}`.toLowerCase().includes(word)))
    .slice(0, 40);
  const active = Math.min(selected, shown.length - 1);
  const choose = (command: Command | undefined) => {
    if (!command || app.busy) return;
    setOpen(false);
    command.run();
  };

  return (
    <div className="overlay launcher-overlay" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) setOpen(false); }}>
      <section className="dialog launcher-dialog" role="dialog" aria-modal="true" aria-label="Command palette">
        <input
          autoFocus
          className="launcher-search"
          role="combobox"
          aria-expanded="true"
          aria-controls="palette-results"
          aria-activedescendant={shown[active] ? `palette-${shown[active].id}` : undefined}
          aria-label="Search pages, skills and actions"
          placeholder="Search pages, skills and actions..."
          value={query}
          onChange={(event) => { setQuery(event.target.value); setSelected(0); }}
          onKeyDown={(event) => {
            if (event.key === "Escape") setOpen(false);
            else if (event.key === "Enter") choose(shown[active]);
            else if (event.key === "ArrowDown") setSelected(Math.min(active + 1, shown.length - 1));
            else if (event.key === "ArrowUp") setSelected(Math.max(active - 1, 0));
            else return;
            event.preventDefault();
          }}
        />
        <div className="launcher-results" id="palette-results" role="listbox" ref={list}>
          {shown.length === 0 && <div className="empty"><strong>Nothing found</strong></div>}
          {shown.map((command, index) => (
            <button key={command.id} id={`palette-${command.id}`} role="option" aria-selected={index === active} tabIndex={-1} className={index === active ? "launcher-skill selected" : "launcher-skill"} onClick={() => choose(command)}>
              <span><strong>{command.label}</strong><small>{command.hint}</small></span>
            </button>
          ))}
        </div>
      </section>
    </div>
  );
}
