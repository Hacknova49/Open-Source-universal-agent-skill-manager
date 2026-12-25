import { LayoutGrid, List } from "lucide-react";
import type { ViewProps } from "../../hooks/useUasm";
import { Menu } from "../ui/Menu";
import { Monogram, SearchField, Segmented } from "../ui/controls";

const SORTS = { name: "Sort by name", category: "Sort by category", version: "Sort by version" };

export function SkillsView({ app }: ViewProps) {
  const {
    activeCategory,
    categories,
    editSkillCategory,
    editSkillTags,
    exportSkills,
    inspectSkill,
    openLauncher,
    openSync,
    removeSkill,
    search,
    selectedSkillIds,
    setCategory,
    setMetadataSkill,
    setSearch,
    setSelectedSkillIds,
    setSkillLayout,
    setSkillSort,
    skillLayout,
    skillSort,
    toggleVisibleSkillSelection,
    visibleSkills,
  } = app;
  const allSelected = visibleSkills.length > 0 && visibleSkills.every((skill) => selectedSkillIds.includes(skill.id));
  // "All" and one category say nothing about a skill.
  const categorized = categories.length > 2;

  return (
    <>
      <div className="toolbar">
        <SearchField aria-label="Search skills" value={search} onChange={(event) => setSearch(event.target.value)} placeholder="Search skills, or #tag" />
        {categorized && (
          <select aria-label="Category" value={activeCategory} onChange={(event) => setCategory(event.target.value)}>
            {categories.map((value) => <option key={value} value={value}>{value === "All" ? "All categories" : value}</option>)}
          </select>
        )}
        <Segmented
          label="Skill layout"
          value={skillLayout}
          onChange={setSkillLayout}
          options={[{ value: "grid", label: <LayoutGrid role="img" aria-label="Grid" /> }, { value: "list", label: <List role="img" aria-label="List" /> }]}
        />
        <Menu
          label="Sort and select"
          items={[
            ...(Object.keys(SORTS) as (keyof typeof SORTS)[]).map((value) => ({ label: `${SORTS[value]}${skillSort === value ? "  ✓" : ""}`, run: () => setSkillSort(value) })),
            { label: allSelected ? "Clear selection" : "Select all", disabled: visibleSkills.length === 0, run: toggleVisibleSkillSelection },
          ]}
        />
      </div>
      {visibleSkills.length === 0 ? (
        <div className="empty large"><strong>No skills here</strong><p>Import a skill, or change the search.</p></div>
      ) : (
        <div className={`${skillLayout === "grid" ? "cards" : "skill-list"}${selectedSkillIds.length > 0 ? " selecting" : ""}`}>
          {visibleSkills.map((skill) => {
            const selected = selectedSkillIds.includes(skill.id);
            return (
              <article className={selected ? "card skill selected" : "card skill"} key={skill.id}>
                <div className="card-head">
                  <Monogram name={skill.name} />
                  <span className="card-title"><h3>{skill.name}</h3>{categorized && <small>{skill.category}</small>}</span>
                  <input type="checkbox" checked={selected} onChange={() => setSelectedSkillIds((current) => selected ? current.filter((id) => id !== skill.id) : [...current, skill.id])} aria-label={`Select ${skill.name}`} />
                </div>
                <p className="clamp" title={skill.description}>{skill.description}</p>
                <div className="card-actions">
                  <button type="button" className="secondary" onClick={() => openLauncher(skill.id)}>Invoke</button>
                  <div className="tags">{skill.tags.slice(0, 2).map((tag) => <button type="button" key={tag} className="tag" title={`Show skills tagged ${tag}`} onClick={() => setSearch(`#${tag}`)}>#{tag}</button>)}</div>
                  <Menu
                    label={`More actions for ${skill.name}`}
                    items={[
                      { label: "View details", run: () => setMetadataSkill(skill) },
                      { label: "Sync to agents...", run: () => openSync(skill) },
                      { label: "Inspect for risks", run: () => inspectSkill(skill) },
                      { label: "Edit category...", run: () => editSkillCategory(skill) },
                      { label: "Edit tags...", run: () => editSkillTags(skill) },
                      { label: "Export ZIP...", run: () => exportSkills([skill]) },
                      { label: "Remove...", run: () => removeSkill(skill), danger: true },
                    ]}
                  />
                </div>
              </article>
            );
          })}
        </div>
      )}
    </>
  );
}
