import { useState } from "react";
import { X } from "lucide-react";
import type { ViewProps } from "../../hooks/useUasm";
import type { Skill } from "../../types";
import { Dialog } from "../ui/Dialog";
import { tagColour } from "../ui/controls";

/** The same limits as the backend. */
const MAX_TAGS = 20;
const MAX_LENGTH = 32;

export function TagsDialog({ app, state }: ViewProps) {
  return app.tagSkill && <TagsForm key={app.tagSkill.id} app={app} state={state} skill={app.tagSkill} />;
}

const same = (left: string, right: string) => left.toLowerCase() === right.toLowerCase();

function TagsForm({ app, state, skill }: ViewProps & { skill: Skill }) {
  const [tags, setTags] = useState(skill.tags);
  const [draft, setDraft] = useState("");
  const close = () => app.setTagSkill(null);
  const full = tags.length >= MAX_TAGS;

  const withTags = (text: string) => text.split(",")
    .map((tag) => tag.trim().replace(/^#+/, ""))
    .reduce((all, tag) => !tag || all.some((known) => same(known, tag)) ? all : [...all, tag], tags)
    .slice(0, MAX_TAGS);
  const add = (text: string) => {
    setTags(withTags(text));
    setDraft("");
  };
  const known = [...new Map(state.skills.flatMap((item) => item.tags).map((tag) => [tag.toLowerCase(), tag])).values()]
    .filter((tag) => !tags.some((used) => same(used, tag)) && tag.toLowerCase().includes(draft.trim().toLowerCase()))
    .sort((left, right) => left.localeCompare(right));

  return (
    <Dialog
      label={`Tags of ${skill.name}`}
      eyebrow="Tags"
      title={skill.name}
      closeOnBackdrop={false}
      onClose={close}
      footer={<>
        <button type="button" className="secondary" onClick={close}>Cancel</button>
        <button type="button" className="primary" onClick={() => app.saveSkillTags(skill, withTags(draft))}>Save tags</button>
      </>}
    >
      <p>New skills are tagged automatically. Tags are kept in UASM; the skill's files do not change.</p>
      {tags.length > 0 && (
        <div className="tags" role="list" aria-label="Tags">
          {tags.map((tag) => (
            <span role="listitem" key={tag} className={`tag pill ${tagColour(tag)}`}>{tag}<button type="button" aria-label={`Remove tag ${tag}`} onClick={() => setTags(tags.filter((item) => item !== tag))}><X aria-hidden /></button></span>
          ))}
        </div>
      )}
      <form className="tag-form" onSubmit={(event) => { event.preventDefault(); add(draft); }}>
        <input autoFocus aria-label="New tag" placeholder={full ? `At most ${MAX_TAGS} tags` : "Type a tag, then press Enter"} maxLength={MAX_LENGTH} disabled={full} value={draft} onChange={(event) => event.target.value.endsWith(",") ? add(event.target.value) : setDraft(event.target.value)} />
        <button type="submit" className="secondary" disabled={full || !draft.trim()}>Add</button>
      </form>
      {known.length > 0 && !full && (
        <div className="tags" role="group" aria-label="Tags you already use">
          {known.slice(0, 20).map((tag) => <button type="button" key={tag} className={`tag pill ${tagColour(tag)}`} aria-label={`Add tag ${tag}`} onClick={() => add(tag)}>{tag}</button>)}
        </div>
      )}
    </Dialog>
  );
}
