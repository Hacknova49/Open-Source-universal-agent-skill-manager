import { useState } from "react";
import { Check } from "lucide-react";
import type { Preset, Skill } from "../../types";
import { tagColour } from "./controls";

type SkillSet = { key: string; name: string; skillIds: string[] };
type ChipsProps = { label: string; what: string; sets: SkillSet[]; selected: string[]; onChange: (skillIds: string[]) => void };

/** More than this push the list of skills out of the dialog. */
const SHOWN = 10;

/** Chooses all skills of a set at once, or none of them. */
function SetChips({ label, what, sets, selected, onChange }: ChipsProps) {
  const [all, setAll] = useState(false);
  if (sets.length === 0) return null;
  return (
    <div className="tags" role="group" aria-label={label}>
      <small className="chips-label">{label}</small>
      {(all ? sets : sets.slice(0, SHOWN)).map(({ key, name, skillIds }) => {
        const chosen = skillIds.every((id) => selected.includes(id));
        return (
          <button
            type="button"
            key={key}
            className={`tag pill ${tagColour(name)}`}
            aria-pressed={chosen}
            title={chosen ? `Leave out the skills ${what} ${name}` : `Choose the skills ${what} ${name}`}
            onClick={() => onChange(chosen ? selected.filter((id) => !skillIds.includes(id)) : [...new Set([...selected, ...skillIds])])}
          >
            {chosen && <Check aria-hidden />}{name} ({skillIds.length})
          </button>
        );
      })}
      {sets.length > SHOWN && <button type="button" className="tag pill" aria-expanded={all} onClick={() => setAll(!all)}>{all ? "Show fewer" : `+${sets.length - SHOWN} more`}</button>}
    </div>
  );
}

type Props = { selected: string[]; onChange: (skillIds: string[]) => void };

export function GroupChips({ groups, ...props }: Props & { groups: Preset[] }) {
  const sets = groups.filter((group) => group.skillIds.length > 0).map((group) => ({ ...group, key: String(group.id) }));
  return <SetChips label="Add a whole group" what="of" sets={sets} {...props} />;
}

/** Tags with the most skills are first. */
export function TagChips({ skills, ...props }: Props & { skills: Skill[] }) {
  const sets = new Map<string, SkillSet>();
  for (const skill of skills) {
    for (const tag of skill.tags) {
      const key = tag.toLowerCase();
      const set = sets.get(key) ?? { key, name: tag, skillIds: [] };
      if (!set.skillIds.includes(skill.id)) set.skillIds.push(skill.id);
      sets.set(key, set);
    }
  }
  const sorted = [...sets.values()].sort((left, right) => right.skillIds.length - left.skillIds.length || left.name.localeCompare(right.name));
  return <SetChips label="Add all skills with a tag" what="tagged" sets={sorted} {...props} />;
}
