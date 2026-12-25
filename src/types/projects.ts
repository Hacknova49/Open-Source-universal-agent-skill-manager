import type { MarketplaceSkill, SecurityReport } from "../types";

export type Project = {
  id: number;
  name: string;
  path: string;
  /** The folder cannot be found, for example because its drive is disconnected. */
  missing: boolean;
};

/** A folder in a project that agents search for skills. */
export type ProjectFolder = {
  /** Relative to the project, such as .claude/skills. */
  path: string;
  agentIds: string[];
  exists: boolean;
  /** Why UASM does not use this folder. */
  problem: string | null;
};

export type ProjectSkill = {
  name: string;
  description: string;
  folder: string;
  directory: string;
  path: string;
  /** Compared with the library; "project" means that the library does not have it. */
  status: "same" | "different" | "project" | "linked" | "unreadable";
  detail: string;
  librarySkillId: string | null;
};

export type TeamSkill = {
  name: string;
  folder: string;
  targets: string[];
  missingTargets: string[];
  status: "installed" | "library" | "github" | "unavailable" | "invalid";
  detail: string;
  librarySkillId: string | null;
  /** The GitHub repository, as owner/repository. */
  source: string | null;
  link: string | null;
};

export type TeamList = {
  error: string | null;
  skills: TeamSkill[];
};

export type ProjectTechnology = {
  name: string;
  file: string;
  searchTerm: string;
};

export type ProjectSuggestion = {
  skillId: string;
  name: string;
  description: string;
  reason: string;
};

export type ProjectDetails = {
  project: Project;
  folders: ProjectFolder[];
  skills: ProjectSkill[];
  team: TeamList | null;
  technologies: ProjectTechnology[];
  suggestions: ProjectSuggestion[];
};

export type ProjectResult = {
  details: ProjectDetails;
  changed: number;
  notes: string[];
};

/** How a project skill differs from the library, and what the inspection found in it. */
export type ProjectSkillReview = {
  name: string;
  folder: string;
  directory: string;
  inLibrary: boolean;
  hash: string;
  /** Files that differ, each with "added", "removed" or "changed". */
  files: [string, string][];
  securityReport: SecurityReport;
};

export type ProjectSearch = {
  term: string;
  results: MarketplaceSkill[];
};
