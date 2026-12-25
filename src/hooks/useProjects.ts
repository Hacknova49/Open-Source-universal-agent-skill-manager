import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { confirm, open } from "@tauri-apps/plugin-dialog";
import type { MarketplaceSkill, StagedSkill } from "../types";
import type { Project, ProjectDetails, ProjectResult, ProjectSearch, ProjectSkill, ProjectSkillReview } from "../types/projects";
import type { PartOptions } from "./partOptions";

type ShowStaged = (skills: StagedSkill[]) => void;

/** Skills that live inside code projects, next to the library. */
export function useProjects({ state, view, setBusy, setError, setStatusMessage, refresh }: PartOptions) {
  const [projects, setProjects] = useState<Project[] | null>(null);
  /** The chosen project; the first one is shown until the user chooses. */
  const [projectId, setProjectId] = useState<number | null>(null);
  const [details, setDetails] = useState<ProjectDetails | null>(null);
  const [review, setReview] = useState<ProjectSkillReview | null>(null);
  const [draft, setDraft] = useState<{ skillIds: string[]; folders: string[] } | null>(null);
  const [search, setSearch] = useState<ProjectSearch | null>(null);
  const skills = state?.skills;
  const initialized = Boolean(state?.initialized);

  async function run(message: string, task: () => Promise<void>) {
    setBusy(message);
    setError("");
    try {
      await task();
      return true;
    } catch (reason) {
      setError(String(reason));
      return false;
    } finally {
      setBusy("");
    }
  }

  // The comparison depends on the library, so it is made again when the library changes.
  useEffect(() => {
    if (view !== "projects" || !initialized) return;
    let current = true;
    async function load() {
      const loaded = await invoke<Project[]>("get_projects");
      if (!current) return;
      setProjects(loaded);
      const shown = loaded.find((project) => project.id === projectId) ?? loaded[0];
      const next = shown ? await invoke<ProjectDetails>("get_project", { projectId: shown.id }) : null;
      if (current) setDetails(next);
    }
    load().catch((reason) => { if (current) setError(String(reason)); });
    return () => { current = false; };
  }, [view, initialized, skills, projectId]);

  function showProject(id: number | null) {
    if (id !== null && id === details?.project.id) return;
    setDetails(null);
    setReview(null);
    setDraft(null);
    setSearch(null);
    setProjectId(id);
  }

  async function addProject() {
    const folder = await open({ directory: true, multiple: false, title: "Choose the folder of a project" });
    if (typeof folder !== "string") return;
    await run("Adding project...", async () => {
      const loaded = await invoke<Project[]>("add_project", { path: folder });
      const added = loaded.find((project) => !projects?.some((known) => known.id === project.id));
      setProjects(loaded);
      if (added) showProject(added.id);
      else setStatusMessage("This project is already in the list.");
    });
  }

  async function forgetProject(project: Project) {
    if (!await confirm(`Take "${project.name}" off the list? The project and its skills are not changed.`)) return;
    await run("Updating the list...", async () => {
      const loaded = await invoke<Project[]>("forget_project", { projectId: project.id });
      setProjects(loaded);
      if (!details || details.project.id === project.id) showProject(loaded[0]?.id ?? null);
    });
  }

  function showResult(result: ProjectResult, message: string) {
    setDetails(result.details);
    if (message) setStatusMessage(message);
    if (result.notes.length > 0) setError(result.notes.join("\n"));
  }

  const count = (amount: number) => `${amount} ${amount === 1 ? "copy" : "copies"}`;

  async function addSkills(skillIds: string[], folders: string[]) {
    if (!details) return;
    const { id, name } = details.project;
    const added = await run(`Adding skills to ${name}...`, async () => {
      const result = await invoke<ProjectResult>("add_skills_to_project", { projectId: id, skillIds, folders });
      showResult(result, result.changed > 0
        ? `Added ${count(result.changed)} to ${name}. Commit them to share them with your team.`
        : result.notes.length > 0 ? "" : `${name} already has these skills.`);
    });
    if (added) setDraft(null);
  }

  const reviewSkill = (skill: ProjectSkill) => run(`Comparing and inspecting ${skill.name}...`, async () => {
    if (!details) return;
    setReview(await invoke<ProjectSkillReview>("review_project_skill", {
      projectId: details.project.id, folder: skill.folder, directory: skill.directory,
    }));
  });

  /** Replaces the reviewed project version with the library version. */
  async function updateFromLibrary() {
    if (!details || !review) return;
    const { folder, directory, name } = review;
    const updated = await run(`Updating ${name}...`, async () => {
      showResult(
        await invoke<ProjectResult>("update_project_skill", { projectId: details.project.id, folder, directory }),
        `"${name}" in the project is now the library version. The replaced version is in Backups.`,
      );
    });
    if (updated) setReview(null);
  }

  /** Copies the reviewed project version into the library. */
  async function saveToLibrary() {
    if (!details || !review) return;
    const { folder, directory, name, hash, inLibrary } = review;
    const saved = await run(`Saving ${name} to the library...`, async () => {
      const result = await invoke<ProjectResult>("save_project_skill_to_library", {
        projectId: details.project.id, folder, directory, reviewedHash: hash,
      });
      showResult(result, inLibrary
        ? `The library now has the project version of "${name}". The replaced version is in Backups.`
        : `Added "${name}" to the library.`);
    });
    if (!saved) return;
    setReview(null);
    await refresh().catch((reason) => setError(String(reason)));
  }

  async function removeSkill(skill: ProjectSkill) {
    if (!details) return;
    const { id, name } = details.project;
    if (!await confirm(`Remove "${skill.name}" from ${skill.folder} in ${name}? A copy is kept in Backups, and the library is not changed.`)) return;
    await run(`Removing ${skill.name}...`, async () => {
      showResult(
        await invoke<ProjectResult>("remove_project_skill", { projectId: id, folder: skill.folder, directory: skill.directory }),
        `Removed "${skill.name}" from ${name}. A copy is in Backups.`,
      );
    });
  }

  async function saveTeamList() {
    if (!details) return;
    const present = new Set(details.skills.map((skill) => skill.directory));
    const dropped = details.team?.skills.filter((skill) => !present.has(skill.folder)) ?? [];
    if (dropped.length > 0 && !await confirm(`The team list will no longer have ${dropped.map((skill) => `"${skill.name}"`).join(", ")}, because the project does not have ${dropped.length === 1 ? "it" : "them"}. Save the list anyway?`)) return;
    await run("Saving the team list...", async () => {
      const result = await invoke<ProjectResult>("write_team_manifest", { projectId: details.project.id });
      showResult(result, result.changed > 0 ? "Saved uasm-skills.json. Commit it to share it with your team." : "The team list is already up to date.");
    });
  }

  const previewLink = (name: string, link: string, show: ShowStaged) => run(`Downloading and inspecting ${name}...`, async () => {
    show(await invoke<StagedSkill[]>("preview_github_source", { repositoryUrl: link }));
  });

  /** Copies what the library has, then opens the review of the first skill it does not have. */
  async function installTeamSkills(show: ShowStaged) {
    if (!details) return;
    await run("Installing missing skills...", async () => {
      const result = await invoke<ProjectResult>("install_team_skills", { projectId: details.project.id });
      const waiting = result.details.team?.skills.filter((skill) => skill.status === "github") ?? [];
      const parts = [
        result.changed > 0 ? `Added ${count(result.changed)} from your library.` : "",
        waiting.length > 0 ? `${waiting.length} ${waiting.length === 1 ? "skill comes" : "skills come"} from GitHub and ${waiting.length === 1 ? "needs" : "need"} your review.` : "",
      ];
      showResult(result, parts.filter(Boolean).join(" ") || "No other skill can be installed automatically.");
      const first = waiting[0];
      if (!first?.link) return;
      setBusy(`Downloading and inspecting ${first.name}...`);
      show(await invoke<StagedSkill[]>("preview_github_source", { repositoryUrl: first.link }));
    });
  }

  const searchFor = (term: string) => run(`Searching skills.sh for ${term}...`, async () => {
    setSearch({ term, results: await invoke<MarketplaceSkill[]>("search_marketplace", { query: term }) });
  });

  const previewResult = (item: MarketplaceSkill, show: ShowStaged) => run(`Downloading and inspecting ${item.name}...`, async () => {
    show(await invoke<StagedSkill[]>("preview_marketplace_skill", { source: item.source, skillId: item.skillId }));
  });

  return {
    projects,
    details,
    showProject,
    addProject,
    forgetProject,
    draft,
    setDraft,
    addSkills,
    review,
    setReview,
    reviewSkill,
    updateFromLibrary,
    saveToLibrary,
    removeSkill,
    saveTeamList,
    installTeamSkills,
    previewLink,
    search,
    setSearch,
    searchFor,
    previewResult,
  };
}
