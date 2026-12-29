import { useState } from "react";
import type { ViewProps } from "../../hooks/useUasm";
import { Dialog } from "../ui/Dialog";
import { GroupChips, TagChips } from "../ui/GroupChips";
import { SearchField } from "../ui/controls";

export function PresetDialog({ app, state }: ViewProps) {
  const { busy, groupNamed, groups, presetDraft, savePreset, setPresetDraft } = app;
  const [filter, setFilter] = useState("");
  if (!presetDraft) return null;

  const { kind } = presetDraft;
  const existing = kind === "group" && presetDraft.id === null ? groupNamed(presetDraft.name) : undefined;
  const query = filter.trim().toLowerCase();
  const shown = state.skills.filter((skill) => `${skill.name} ${skill.category} ${skill.tags.join(" ")}`.toLowerCase().includes(query));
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
      title={presetDraft.id !== null ? `Edit ${kind}` : existing ? `Add to ${existing.name}` : `New ${kind}`}
      onClose={close}
      closeLabel={`Close ${kind}`}
      footer={<>
        <button type="button" className="secondary" onClick={close}>Cancel</button>
        <button type="submit" form="preset-form" className="primary" disabled={Boolean(busy) || !presetDraft.name.trim() || presetDraft.skillIds.length === 0}>Save {kind} ({presetDraft.skillIds.length})</button>
      </>}
    >
      <form id="preset-form" onSubmit={(event) => { event.preventDefault(); savePreset(); }}>
        <input autoFocus aria-label={kind === "group" ? "Group name" : "Preset name"} list={kind === "group" && presetDraft.id === null ? "known-groups" : undefined} placeholder={kind === "group" ? "Name, for example Blender" : "Name, for example Frontend work"} maxLength={60} value={presetDraft.name} onChange={(event) => setPresetDraft({ ...presetDraft, name: event.target.value })} />
        {kind === "group" && <datalist id="known-groups">{groups.map((group) => <option key={group.id} value={group.name} />)}</datalist>}
        {existing && <p>This group exists. The chosen skills are added to it.</p>}
        {kind === "preset" && <GroupChips groups={groups} selected={presetDraft.skillIds} onChange={(skillIds) => setPresetDraft({ ...presetDraft, skillIds })} />}
        <TagChips skills={state.skills} selected={presetDraft.skillIds} onChange={(skillIds) => setPresetDraft({ ...presetDraft, skillIds })} />
        <SearchField aria-label="Filter skills" placeholder="Filter skills or tags" value={filter} onChange={(event) => setFilter(event.target.value)} />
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
