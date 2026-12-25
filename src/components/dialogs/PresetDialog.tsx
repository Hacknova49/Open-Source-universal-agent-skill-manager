import { useState } from "react";
import type { ViewProps } from "../../hooks/useUasm";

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
    <div className="overlay" role="presentation" onMouseDown={(event) => { if (event.target === event.currentTarget) close(); }}>
      <section className="dialog" role="dialog" aria-modal="true" aria-label={presetDraft.id === null ? "New preset" : "Edit preset"}>
        <div className="dialog-head"><div><p className="eyebrow">PRESET</p><h2>{presetDraft.id === null ? "New preset" : "Edit preset"}</h2></div><button onClick={close} aria-label="Close preset">×</button></div>
        <form className="preset-form" onSubmit={(event) => { event.preventDefault(); savePreset(); }}>
          <input aria-label="Preset name" placeholder="Name, for example Frontend work" maxLength={60} value={presetDraft.name} onChange={(event) => setPresetDraft({ ...presetDraft, name: event.target.value })} />
          <input aria-label="Filter skills" placeholder="Filter skills..." value={filter} onChange={(event) => setFilter(event.target.value)} />
          <div className="dialog-agents preset-skills">
            {shown.map((skill) => (
              <label key={skill.id}>
                <input type="checkbox" checked={presetDraft.skillIds.includes(skill.id)} onChange={() => toggle(skill.id)} />
                <span><strong>{skill.name}</strong><small>{skill.category}</small></span>
              </label>
            ))}
          </div>
          <div className="dialog-actions">
            <button type="button" className="secondary" onClick={close}>Cancel</button>
            <button type="submit" className="primary" disabled={Boolean(busy) || !presetDraft.name.trim() || presetDraft.skillIds.length === 0}>Save preset ({presetDraft.skillIds.length})</button>
          </div>
        </form>
      </section>
    </div>
  );
}
