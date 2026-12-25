import type { ViewProps } from "../../hooks/useUasm";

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

  return (
    <>
      <div className="toolbar">
        <input value={search} onChange={(event) => setSearch(event.target.value)} placeholder="Search skills, or #tag..." />
        <select value={activeCategory} onChange={(event) => setCategory(event.target.value)}>
          {categories.map((value) => <option key={value}>{value}</option>)}
        </select>
        <select aria-label="Sort skills" value={skillSort} onChange={(event) => setSkillSort(event.target.value as typeof skillSort)}>
          <option value="name">Sort: name</option>
          <option value="category">Sort: category</option>
          <option value="version">Sort: version</option>
        </select>
        <div className="layout-toggle" aria-label="Skill layout">
          <button className={skillLayout === "grid" ? "active" : ""} aria-pressed={skillLayout === "grid"} onClick={() => setSkillLayout("grid")}>Grid</button>
          <button className={skillLayout === "list" ? "active" : ""} aria-pressed={skillLayout === "list"} onClick={() => setSkillLayout("list")}>List</button>
        </div>
        <button className="secondary" onClick={toggleVisibleSkillSelection}>
          {visibleSkills.length > 0 && visibleSkills.every((skill) => selectedSkillIds.includes(skill.id)) ? "Clear visible selection" : "Select visible"}
        </button>
      </div>
      {visibleSkills.length === 0 ? (
        <div className="empty large"><strong>No skills match this view</strong><p>Import a folder containing SKILL.md or download a ZIP archive.</p></div>
      ) : (
        <div className={skillLayout === "grid" ? "skill-grid" : "skill-grid list-layout"}>
          {visibleSkills.map((skill) => (
            <article className="skill-card" key={skill.id}>
              <div className="card-top">
                <span className="skill-icon">{skill.name.charAt(0).toUpperCase()}</span>
                <span className="card-meta"><span className="tag">{skill.category}</span><label className="skill-select"><input type="checkbox" checked={selectedSkillIds.includes(skill.id)} onChange={() => setSelectedSkillIds((current) => current.includes(skill.id) ? current.filter((id) => id !== skill.id) : [...current, skill.id])} aria-label={`Select ${skill.name} for export`} />Select</label></span>
              </div>
              <h3>{skill.name}</h3>
              <p>{skill.description}</p>
              {skill.tags.length > 0 && <div className="skill-tags">{skill.tags.map((tag) => <button key={tag} className="tag" title={`Show skills tagged ${tag}`} onClick={() => setSearch(`#${tag}`)}>#{tag}</button>)}</div>}
              <div className="card-actions">
                <button className="secondary" onClick={() => inspectSkill(skill)}>Inspect</button>
                <button className="secondary" onClick={() => openSync(skill)}>Sync</button>
                <button className="primary" onClick={() => openLauncher(skill.id)}>Invoke</button>
              </div>
              <div className="card-links">
                <button className="text-button" onClick={() => setMetadataSkill(skill)}>Details</button>
                <button className="text-button" onClick={() => exportSkills([skill])}>Export</button>
                <button className="text-button" onClick={() => editSkillCategory(skill)}>Category</button>
                <button className="text-button" onClick={() => editSkillTags(skill)}>Tags</button>
                <button className="text-button danger" onClick={() => removeSkill(skill)}>Remove</button>
              </div>
            </article>
          ))}
        </div>
      )}
    </>
  );
}
