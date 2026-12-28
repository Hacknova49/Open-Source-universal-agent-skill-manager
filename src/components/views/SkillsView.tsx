import { useMemo } from "react";
import { Folder, GitBranch, LayoutGrid, List, Plus } from "lucide-react";
import type { ViewProps } from "../../hooks/useUasm";
import type { Agent, Skill } from "../../types";
import { AgentLogo } from "../ui/AgentLogo";
import { Menu } from "../ui/Menu";
import { SearchField, Segmented, SkillDot, tagColour } from "../ui/controls";

const SORTS = { name: "Sort by name", category: "Sort by category", version: "Sort by version" };

/** More than this do not fit next to the source in a narrow card. */
const SHOWN_TAGS = 3;
const SHOWN_AGENTS = 5;

export function SkillsView({ app }: ViewProps) {
  const {
    activeCategory,
    capabilities,
    capabilityAgents,
    categories,
    editSkillCategory,
    detectedAgents,
    exportSkills,
    inspectSkill,
    openLauncher,
    openSync,
    removeSkill,
    search,
    selectedSkillIds,
    setCategory,
    setGlobalSkill,
    setMetadataSkill,
    setSearch,
    setSelectedSkillIds,
    setSkillLayout,
    setSkillSort,
    setTagSkill,
    skillLayout,
    skillSort,
    toggleVisibleSkillSelection,
    visibleSkills,
  } = app;
  const allSelected = visibleSkills.length > 0 && visibleSkills.every((skill) => selectedSkillIds.includes(skill.id));
  // "All" and one category say nothing about a skill.
  const categorized = categories.length > 2;

  const agentsBySkill = useMemo(() => {
    const bySkill = new Map<string, Set<string>>();
    for (const { skillId, agentId, status } of capabilities) {
      if (status !== "enabled" && status !== "installed") continue;
      bySkill.set(skillId, (bySkill.get(skillId) ?? new Set()).add(agentId));
    }
    return bySkill;
  }, [capabilities]);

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
                  <SkillDot name={skill.name} />
                  <h3 className="card-title">{skill.name}</h3>
                  <input type="checkbox" checked={selected} onChange={() => setSelectedSkillIds((current) => selected ? current.filter((id) => id !== skill.id) : [...current, skill.id])} aria-label={`Select ${skill.name}`} />
                </div>
                <p className="clamp" title={skill.description}>{skill.description}</p>
                <div className="tags">
                  {skill.tags.slice(0, SHOWN_TAGS).map((tag) => <button type="button" key={tag} className={`tag pill ${tagColour(tag)}`} title={`Show skills tagged ${tag}`} onClick={() => setSearch(`#${tag}`)}>{tag}</button>)}
                  {skill.tags.length > SHOWN_TAGS && <span className="tag pill" title={skill.tags.slice(SHOWN_TAGS).join(", ")}>+{skill.tags.length - SHOWN_TAGS}</span>}
                  <button type="button" className="tag pill add-tag" aria-label={`Edit tags of ${skill.name}`} title="Edit tags" onClick={() => setTagSkill(skill)}><Plus aria-hidden />{skill.tags.length === 0 && "Add tag"}</button>
                </div>
                <div className="card-actions">
                  <button type="button" className="secondary" onClick={() => openLauncher(skill.id)}>Invoke</button>
                  <Menu
                    label={`More actions for ${skill.name}`}
                    items={[
                      { label: "View details", run: () => setMetadataSkill(skill) },
                      { label: "Sync to agents...", run: () => openSync([skill]) },
                      { label: "Inspect for risks", run: () => inspectSkill(skill) },
                      { label: "Edit category...", run: () => editSkillCategory(skill) },
                      { label: "Edit tags...", run: () => setTagSkill(skill) },
                      { label: "Export ZIP...", run: () => exportSkills([skill]) },
                      { label: "Remove...", run: () => removeSkill(skill), danger: true },
                    ]}
                  />
                </div>
                <div className="card-foot">
                  <SkillSource skill={skill} />
                  <button type="button" className="category" title={`Show ${skill.category} skills`} onClick={() => setCategory(skill.category)}>{skill.category}</button>
                  <SkillAgents
                    skill={skill}
                    agents={capabilityAgents.filter((agent) => agentsBySkill.get(skill.id)?.has(agent.id))}
                    missing={detectedAgents.filter((agent) => !agentsBySkill.get(skill.id)?.has(agent.id))}
                    turnOn={(agent) => setGlobalSkill(skill, agent, true)}
                    sync={() => openSync([skill])}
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

function SkillSource({ skill }: { skill: Skill }) {
  const github = skill.source.startsWith("github.com/");
  return <span className="source" title={skill.source}>{github ? <GitBranch aria-hidden /> : <Folder aria-hidden />}{github ? "GitHub" : skill.source}</span>;
}

type SkillAgentsProps = { skill: Skill; agents: Agent[]; missing: Agent[]; turnOn: (agent: Agent) => void; sync: () => void };

/** The logos of the agents that have the skill, and a button to give it to others. */
function SkillAgents({ skill, agents, missing, turnOn, sync }: SkillAgentsProps) {
  const hidden = agents.slice(SHOWN_AGENTS);
  return (
    <div className="skill-agents">
      {agents.slice(0, SHOWN_AGENTS).map((agent) => <span key={agent.id} role="img" aria-label={agent.name} title={agent.name}><AgentLogo agent={agent} /></span>)}
      {hidden.length > 0 && <small title={hidden.map((agent) => agent.name).join(", ")}>+{hidden.length}</small>}
      {missing.length > 0 && (
        <Menu
          label={`Add ${skill.name} to an agent`}
          icon={<Plus aria-hidden />}
          items={[
            ...missing.filter((agent) => agent.connected).map((agent) => ({ label: `Turn on for ${agent.name}`, run: () => turnOn(agent) })),
            missing.some((agent) => !agent.connected) && { label: "Sync to agents...", run: sync },
          ]}
        />
      )}
    </div>
  );
}
