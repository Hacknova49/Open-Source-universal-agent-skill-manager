import { useState } from "react";
import type { ViewProps } from "../../hooks/useUasm";
import { Dialog } from "../ui/Dialog";
import { SearchField } from "../ui/controls";

export function PresetDialog({ app, state }: ViewProps) {
  const { busy, presetDraft, savePreset, setPresetDraft } = app;
  const [filter, setFilter] = useState("");
  if (!presetDraft) return null;

  const query = filter.trim().toLowerCase();
  const shown = state.skills.filter((skill) => `${skill.name} ${skill.category}`.toLowerCase().includes(query));
  const toggle = (id: string) => setPresetDraft({
    ...presetDraft,
    skillIds: presetDraft.skillIds.includes(id) ? presetDraft.skillIds.filter((item) => item !== id) : [...presetDraft.skillIds, id],
  });
  const close = () => {
    setFilter("");
    setPresetDraft(null);
  };

  return (
    <Dialog
      title={presetDraft.id === null ? "New preset" : "Edit preset"}
      onClose={close}
      closeLabel="Close preset"
      footer={<>
        <button type="button" className="secondary" onClick={close}>Cancel</button>
        <button type="submit" form="preset-form" className="primary" disabled={Boolean(busy) || !presetDraft.name.trim() || presetDraft.skillIds.length === 0}>Save preset ({presetDraft.skillIds.length})</button>
      </>}
    >
      <form id="preset-form" onSubmit={(event) => { event.preventDefault(); savePreset(); }}>
        <input autoFocus aria-label="Preset name" placeholder="Name, for example Frontend work" maxLength={60} value={presetDraft.name} onChange={(event) => setPresetDraft({ ...presetDraft, name: event.target.value })} />
        <SearchField aria-label="Filter skills" placeholder="Filter skills" value={filter} onChange={(event) => setFilter(event.target.value)} />
        <div className="choices tall">
          {shown.map((skill) => (
            <label key={skill.id}>
              <input type="checkbox" checked={presetDraft.skillIds.includes(skill.id)} onChange={() => toggle(skill.id)} />
              <span><strong>{skill.name}</strong><small>{skill.category}</small></span>
            </label>
          ))}
        </div>
      </form>
    </Dialog>
  );
}
