import { useState } from "react";
import type { useProjects } from "../../hooks/useProjects";
import type { Uasm } from "../../hooks/useUasm";
import type { AppState } from "../../types";
import type { ProjectDetails, ProjectFolder, ProjectSkill, TeamSkill } from "../../types/projects";
import { Dialog } from "../ui/Dialog";
import { GroupChips } from "../ui/GroupChips";
import { Findings } from "../ui/Findings";
import { Hint } from "../ui/Hint";
import { Menu } from "../ui/Menu";
import { SearchField, SkillDot } from "../ui/controls";

type PartProps = { part: ReturnType<typeof useProjects>; app: Uasm; state: AppState };
type SectionProps = PartProps & { details: ProjectDetails };

const SKILL_STATUS: Record<ProjectSkill["status"], { label: string; style: string }> = {
  same: { label: "Same as library", style: "success" },
  different: { label: "Differs from library", style: "risk-medium" },
  project: { label: "Only in this project", style: "" },
  linked: { label: "Link", style: "" },
  unreadable: { label: "Cannot be compared", style: "risk-medium" },
};

const TEAM_STATUS: Record<TeamSkill["status"], { label: string; style: string }> = {
  installed: { label: "In project", style: "success" },
  library: { label: "In your library", style: "risk-medium" },
  github: { label: "Review needed", style: "risk-medium" },
  unavailable: { label: "Source unknown", style: "risk-medium" },
  invalid: { label: "Not valid", style: "risk-high" },
};

/** The folders the project already uses, or else the fewest folders for the installed agents. */
function suggestedFolders(folders: ProjectFolder[], installed: string[]) {
  const usable = folders.filter((folder) => !folder.problem);
  const used = usable.filter((folder) => folder.exists);
  if (used.length > 0) return used.map((folder) => folder.path);
  const waiting = new Set(installed);
  return usable.filter((folder) => {
    const helps = folder.agentIds.some((id) => waiting.has(id));
    folder.agentIds.forEach((id) => waiting.delete(id));
    return helps;
  }).map((folder) => folder.path);
}

export function ProjectsView({ part, app, state }: PartProps) {
  const { addProject, details, forgetProject, projects, showProject } = part;
  const busy = Boolean(app.busy);

  if (!projects) return <div className="empty large"><p>Loading projects...</p></div>;
  if (projects.length === 0) {
    return (
      <div className="empty large">
        <strong>No projects yet</strong>
        <p>Add a code project to manage the skills inside it.</p>
        <button type="button" className="primary" disabled={busy} onClick={addProject}>Add project folder</button>
      </div>
    );
  }

  return (
    <div className="split">
      <section className="panel">
        <div className="panel-heading"><h2>Projects</h2><button type="button" className="link-button" disabled={busy} onClick={addProject}>Add</button></div>
        <div className="source-list">
          {projects.map((project) => {
            const selected = project.id === details?.project.id;
            return (
              <div className={selected ? "source-entry selected" : "source-entry"} key={project.id}>
                <button type="button" className="row" aria-current={selected ? "true" : undefined} title={project.path} disabled={busy} onClick={() => showProject(project.id)}>
                  <span className="row-text"><strong>{project.name}</strong>{project.missing && <small>Folder not found</small>}</span>
                </button>
                <Menu label={`More actions for ${project.name}`} disabled={busy} items={[{ label: "Forget project...", danger: true, run: () => forgetProject(project) }]} />
              </div>
            );
          })}
        </div>
      </section>

      <div className="stack">
        {details?.project.missing && (
          <div className="empty large">
            <strong>{details.project.name} is not here right now</strong>
            <p>UASM expected it at {details.project.path}. Reconnect the drive, or forget the project if it was moved or deleted.</p>
          </div>
        )}
        {details && !details.project.missing && (
          <>
            <SkillsSection part={part} app={app} state={state} details={details} />
            <TeamSection part={part} app={app} state={state} details={details} />
            <SuggestionsSection part={part} app={app} state={state} details={details} />
          </>
        )}
      </div>

      {details && <AddSkillsDialog part={part} app={app} state={state} details={details} />}
      <ReviewDialog part={part} app={app} state={state} />
    </div>
  );
}

function installedAgents(state: AppState) {
  return state.agents.filter((agent) => agent.detected).map((agent) => agent.id);
}

function SkillsSection({ part, app, state, details }: SectionProps) {
  const { removeSkill, reviewSkill, setDraft } = part;
  const busy = Boolean(app.busy);
  const problems = details.folders.filter((folder) => folder.problem);

  return (
    <section className="panel">
      <div className="panel-heading">
        <h2>Skills in {details.project.name}</h2>
        <button type="button" className="link-button" disabled={busy || state.skills.length === 0} onClick={() => setDraft({ skillIds: [], folders: suggestedFolders(details.folders, installedAgents(state)) })}>Add skills...</button>
      </div>
      <div className="rows">
      {problems.map((folder) => <p className="row warning-text" key={folder.path}>{folder.problem}</p>)}
      {details.skills.length === 0 && <p className="row value">No skills yet.</p>}
      {details.skills.map((skill) => {
        const status = SKILL_STATUS[skill.status];
        const place = `${skill.folder}/${skill.directory}`;
        return (
          <div className="row wrap" key={place}>
            <span className="row-text">
              <strong title={place}>{skill.name}</strong>
              {skill.detail && <small>{skill.detail}</small>}
            </span>
            <span className={`tag ${status.style}`}>{status.label}</span>
            {skill.status === "different" && <button type="button" className="link-button" aria-label={`Compare ${place}`} disabled={busy} onClick={() => reviewSkill(skill)}>Compare</button>}
            {skill.status === "project" && <button type="button" className="link-button" aria-label={`Save ${place} to the library`} disabled={busy} onClick={() => reviewSkill(skill)}>Save to library</button>}
            {["same", "different", "project"].includes(skill.status) && <button type="button" className="link-button danger" aria-label={`Remove ${place}`} disabled={busy} onClick={() => removeSkill(skill)}>Remove</button>}
          </div>
        );
      })}
      </div>
    </section>
  );
}

function TeamSection({ part, app, details }: SectionProps) {
  const { installTeamSkills, previewLink, saveTeamList } = part;
  const busy = Boolean(app.busy);
  const { team } = details;
  const missing = team?.skills.filter((skill) => skill.status === "library" || skill.status === "github") ?? [];

  return (
    <section className="panel">
      <div className="panel-heading">
        <h2>Team list</h2><Hint label="the team list">The file uasm-skills.json in the project tells your team which skills it uses and where they come from. On another computer, UASM installs the missing ones from it. Skills from GitHub are inspected and shown to you first; after you install one, choose “Install missing skills” again.</Hint>
        <span>
          {missing.length > 0 && <button type="button" className="link-button" disabled={busy} onClick={() => installTeamSkills(app.setStagedSkills)}>Install missing skills ({missing.length})</button>}
          <button type="button" className="link-button" disabled={busy || details.skills.length === 0 || Boolean(team?.error)} onClick={saveTeamList}>{team ? "Update list" : "Create list"}</button>
        </span>
      </div>
      <div className="rows">
      {!team && <p className="row value">Not created yet.</p>}
      {team?.error && <p className="row warning-text">{team.error}</p>}
      {team?.skills.map((skill, index) => {
        const status = TEAM_STATUS[skill.status];
        const { link } = skill;
        return (
          <div className="row wrap" key={`${skill.folder}-${index}`}>
            <span className="row-text">
              <strong>{skill.name || skill.folder}</strong>
              <small>{[skill.source ?? "No GitHub source", skill.targets.join(", ")].filter(Boolean).join(" · ")}</small>
              {skill.detail && <small>{skill.detail}</small>}
              {skill.status === "unavailable" && <small>Ask the person who made the list for this skill.</small>}
            </span>
            <span className={`tag ${status.style}`}>{status.label}</span>
            {skill.status === "github" && link && <button type="button" className="link-button" aria-label={`Preview ${skill.name}`} disabled={busy} onClick={() => previewLink(skill.name, link, app.setStagedSkills)}>Preview</button>}
          </div>
        );
      })}
      </div>
    </section>
  );
}

function SuggestionsSection({ part, app, state, details }: SectionProps) {
  const { previewResult, search, searchFor, setDraft, setSearch } = part;
  const busy = Boolean(app.busy);
  const { suggestions, technologies } = details;

  return (
    <section className="panel">
      <div className="panel-heading"><h2>Suggestions</h2></div>
      <div className="rows">
      {technologies.length === 0 && <p className="row value">UASM found no known project files, such as package.json or Cargo.toml, in the top folder.</p>}
      {technologies.length > 0 && suggestions.length === 0 && <p className="row value">No other skill in your library fits this project.</p>}
      {suggestions.map((suggestion) => (
        <div className="row wrap" key={suggestion.skillId}>
          <span className="row-text"><strong>{suggestion.name}</strong><small>{suggestion.reason}</small></span>
          <button type="button" className="link-button" aria-label={`Add ${suggestion.name}`} disabled={busy} onClick={() => setDraft({ skillIds: [suggestion.skillId], folders: suggestedFolders(details.folders, installedAgents(state)) })}>Add</button>
        </div>
      ))}
      {technologies.length > 0 && (
        <div className="group"><p>More on skills.sh. Only the word you click is sent.</p><div className="form-line">
          {technologies.slice(0, 8).map((technology) => (
            <button type="button" className="secondary" key={technology.name} title={`${technology.name}, found in ${technology.file}`} disabled={busy} onClick={() => searchFor(technology.searchTerm)}>Search "{technology.searchTerm}"</button>
          ))}
        </div></div>
      )}
      {search && <>
          <div className="row"><strong className="row-text">Results for "{search.term}"</strong><button type="button" className="link-button" onClick={() => setSearch(null)}>Close results</button></div>
          {search.results.length === 0 && <p className="row value">No skills found.</p>}
          {search.results.map((item) => {
            const installed = state.skills.find((skill) => skill.source === `github.com/${item.source}` && [item.name, item.skillId].includes(skill.name));
            return (
              <div className="row wrap" key={item.id}>
                <SkillDot active={installed !== undefined && app.activeSkillIds.has(installed.id)} /><span className="row-text"><strong>{item.name}</strong><small>{item.source} · {item.installs.toLocaleString()} installs</small></span>
                {installed ? <span className="tag success">In library</span> : <button type="button" className="link-button" aria-label={`Preview ${item.name} from ${item.source}`} disabled={busy} onClick={() => previewResult(item, app.setStagedSkills)}>Preview</button>}
              </div>
            );
          })}
      </>}
      </div>
    </section>
  );
}

function AddSkillsDialog({ part, app, state, details }: SectionProps) {
  const { addSkills, draft, setDraft } = part;
  const [filter, setFilter] = useState("");
  if (!draft) return null;

  const close = () => setDraft(null);
  const toggle = (values: string[], value: string) => values.includes(value) ? values.filter((item) => item !== value) : [...values, value];
  const query = filter.trim().toLowerCase();
  // A chosen skill stays visible, so nothing is added unseen.
  const shown = state.skills.filter((skill) => draft.skillIds.includes(skill.id) || `${skill.name} ${skill.description}`.toLowerCase().includes(query));
  const agentName = (id: string) => state.agents.find((agent) => agent.id === id)?.name ?? id;
  const installed = installedAgents(state);
  const isLikely = (folder: ProjectFolder) => folder.exists || draft.folders.includes(folder.path) || folder.agentIds.some((id) => installed.includes(id));
  const folders = details.folders.filter((folder) => !folder.problem);
  const ordered = [...folders.filter(isLikely), ...folders.filter((folder) => !isLikely(folder))];

  return (
    <Dialog
      title={`Add skills to ${details.project.name}`}
      size="medium"
      onClose={close}
      footer={<>
        <button type="button" className="secondary" onClick={close}>Cancel</button>
        <button type="button" className="primary" disabled={Boolean(app.busy) || draft.skillIds.length === 0 || draft.folders.length === 0} onClick={() => addSkills(draft.skillIds, draft.folders)}>Add to project ({draft.skillIds.length})</button>
      </>}
    >
        <h3>Skills from your library</h3>
        <GroupChips groups={app.groups} selected={draft.skillIds} onChange={(skillIds) => setDraft({ ...draft, skillIds })} />
        <SearchField aria-label="Filter skills" placeholder="Filter skills" value={filter} onChange={(event) => setFilter(event.target.value)} />
        <div className="choices">
          {shown.map((skill) => (
            <label key={skill.id}>
              <input type="checkbox" checked={draft.skillIds.includes(skill.id)} onChange={() => setDraft({ ...draft, skillIds: toggle(draft.skillIds, skill.id) })} />
              <span><strong>{skill.name}</strong><small>{skill.description}</small></span>
            </label>
          ))}
        </div>
        <h3>Project folders</h3>
        <div className="choices">
          {ordered.map((folder) => (
            <label key={folder.path}>
              <input type="checkbox" checked={draft.folders.includes(folder.path)} onChange={() => setDraft({ ...draft, folders: toggle(draft.folders, folder.path) })} />
              <span><strong>{folder.path}</strong><small>Read by {folder.agentIds.map(agentName).join(", ")}</small></span>
            </label>
          ))}
        </div>
        <p>Each skill is copied into each chosen folder. A skill that is already there is not replaced.</p>
    </Dialog>
  );
}

function ReviewDialog({ part, app }: PartProps) {
  const { review, saveToLibrary, setReview, updateFromLibrary } = part;
  if (!review) return null;

  const busy = Boolean(app.busy);
  const close = () => setReview(null);
  const report = review.securityReport;

  return (
    <Dialog
      label={`Review ${review.name}`}
      eyebrow="Project skill"
      title={review.name}
      size="medium"
      onClose={close}
      footer={<>
        {review.inLibrary && <button type="button" className="secondary" disabled={busy} onClick={updateFromLibrary}>Use library version in project</button>}
        <button type="button" className="primary" disabled={busy} onClick={saveToLibrary}>{review.inLibrary ? "Use project version in library" : "Save to library"}</button>
      </>}
    >
        <p>{review.inLibrary
          ? "The project and your library have different versions. Choose which one to keep; the other one goes to Backups."
          : "Your library does not have this skill. Saving it there makes it available to your connected agents."}</p>
        <article className="review">
          <div className="review-head"><strong>Version in the project</strong><span className={`tag risk-${report.riskLevel}`}>{report.riskLevel} risk</span></div>
          <small>{review.folder}/{review.directory}</small>
          {review.files.length > 0 && (
            <details open>
              <summary>{review.files.length} {review.files.length === 1 ? "file differs" : "files differ"} from the library</summary>
              <ul>{review.files.map(([file, change]) => <li key={file}>{file} <small>({change})</small></li>)}</ul>
            </details>
          )}
          {report.findings.length === 0 ? <p>No rule matches found; this is not a guarantee of safety.</p> : (
            <details open={report.riskLevel === "high"}>
              <summary>{report.findings.length} {report.findings.length === 1 ? "finding" : "findings"}</summary>
              <Findings findings={report.findings} />
            </details>
          )}
        </article>
    </Dialog>
  );
}
