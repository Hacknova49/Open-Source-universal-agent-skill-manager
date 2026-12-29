import { useMemo } from "react";
import { Folder, GitBranch, LayoutGrid, List, Plus } from "lucide-react";
import { groupTarget } from "../../hooks/useShortcuts";
import type { ViewProps } from "../../hooks/useUasm";
import type { Agent, Preset, Skill } from "../../types";
import { shareActive } from "../../utils/agents";
import { AgentLogo } from "../ui/AgentLogo";
import { Menu } from "../ui/Menu";
import { SearchField, Segmented, SkillDot, StateDot, tagColour } from "../ui/controls";

const SORTS = { name: "Sort by name", category: "Sort by category", tag: "Sort by tag", version: "Sort by version" };

/** More than this do not fit next to the source in a narrow card. */
const SHOWN_TAGS = 3;
const SHOWN_AGENTS = 5;

type Section = { key: string; title: string; skills: Skill[]; group?: Preset };

/** A skill with several tags is in the section of each of them. */
function tagSections(skills: Skill[]): Section[] {
  const sections = new Map<string, Section>();
  for (const skill of skills) {
    for (const tag of skill.tags) {
      const key = tag.toLowerCase();
      if (!sections.has(key)) sections.set(key, { key, title: tag, skills: [] });
      sections.get(key)!.skills.push(skill);
    }
  }
  return [
    ...[...sections.values()].sort((left, right) => left.title.localeCompare(right.title)),
    { key: "", title: "No tags", skills: skills.filter((skill) => skill.tags.length === 0) },
  ];
}

function groupSections(skills: Skill[], groups: Preset[]): Section[] {
  return [
    ...groups.map((group) => ({ key: String(group.id), title: group.name, group, skills: skills.filter((skill) => group.skillIds.includes(skill.id)) })),
    { key: "", title: "Not in a group", skills: skills.filter((skill) => !groups.some((group) => group.skillIds.includes(skill.id))) },
  ];
}

export function SkillsView({ app }: ViewProps) {
  const {
    activeCategory,
    applyPreset,
    busy,
    capabilities,
    capabilityAgents,
    categories,
    connectedAgents,
    editShortcut,
    editSkillCategory,
    detectedAgents,
    exportSkills,
    groupNamed,
    groups,
    inspectSkill,
    openLauncher,
    openSync,
    removeSkill,
    search,
    selectedSkillIds,
    setCategory,
    setGlobalSkill,
    setMetadataSkill,
    setPresetDraft,
    setSearch,
    setSelectedSkillIds,
    setSkillGrouping,
    setSkillLayout,
    setSkillSort,
    setTagSkill,
    skillGrouping,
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

  const card = (skill: Skill) => {
    const selected = selectedSkillIds.includes(skill.id);
    return (
      <article className={selected ? "card skill selected" : "card skill"} key={skill.id}>
        <div className="card-head">
          <SkillDot active={agentsBySkill.has(skill.id)} />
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
              { label: "Set shortcut...", run: () => editShortcut(skill.id) },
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
  };
  const cards = (skills: Skill[]) => (
    <div className={`${skillLayout === "grid" ? "cards" : "skill-list"}${selectedSkillIds.length > 0 ? " selecting" : ""}`}>{skills.map(card)}</div>
  );

  const sections = skillGrouping === "none" ? [] : (skillGrouping === "tag" ? tagSections(visibleSkills) : groupSections(visibleSkills, groups)).filter((section) => section.skills.length > 0);
  const sectionActions = ({ title, skills, group, key }: Section) => {
    const ids = skills.map((skill) => skill.id);
    const known = groupNamed(title);
    const switchable = group && connectedAgents.length > 0;
    return [
      { label: "Select these skills", run: () => setSelectedSkillIds((current) => [...new Set([...current, ...ids])]) },
      skillGrouping === "tag" && key !== "" && { label: known ? `Add to group ${known.name}...` : "Save as group...", run: () => setPresetDraft({ kind: "group", id: null, name: known?.name ?? title, skillIds: ids }) },
      Boolean(group) && { label: "Edit group...", run: () => group && setPresetDraft({ kind: "group", id: group.id, name: group.name, skillIds: group.skillIds }) },
      Boolean(group) && { label: "Set shortcut...", run: () => group && editShortcut(groupTarget(group)) },
      Boolean(switchable) && { label: "Turn on for connected agents", disabled: Boolean(busy), run: () => { if (group) applyPreset(group, connectedAgents, "add", "group"); } },
      Boolean(switchable) && { label: "Turn off for connected agents", disabled: Boolean(busy), run: () => { if (group) applyPreset(group, connectedAgents, "remove", "group"); } },
    ].filter((item) => item !== false);
  };

  return (
    <>
      <div className="toolbar">
        <SearchField aria-label="Search skills" value={search} onChange={(event) => setSearch(event.target.value)} placeholder="Search skills, or #tag" />
        {categorized && (
          <select aria-label="Category" value={activeCategory} onChange={(event) => setCategory(event.target.value)}>
            {categories.map((value) => <option key={value} value={value}>{value === "All" ? "All categories" : value}</option>)}
          </select>
        )}
        <select aria-label="Group skills" value={skillGrouping} onChange={(event) => setSkillGrouping(event.target.value as typeof skillGrouping)}>
          <option value="none">No grouping</option>
          <option value="tag">Group by tag</option>
          <option value="group">Group by skill group</option>
        </select>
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
      ) : skillGrouping === "none" ? (
        cards(visibleSkills)
      ) : sections.map((section) => (
        <details open className="skill-section" key={`${skillGrouping}-${section.key}`}>
          <summary>{section.group && <StateDot state={shareActive(section.group.skillIds, app.activeSkillIds)} />}<h2>{section.title}</h2><small>{section.skills.length}</small><Menu label={`Actions for ${section.title}`} items={sectionActions(section)} /></summary>
          {cards(section.skills)}
        </details>
      ))}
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
