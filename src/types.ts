export type Agent = {
  id: string;
  name: string;
  custom: boolean;
  detected: boolean;
  detectedBy: string | null;
  leftoverConfig: boolean;
  presence: "shown" | "hidden" | null;
  configPath: string | null;
  skillPath: string | null;
  manualPath: string | null;
  nativePath: string | null;
  usesGlobalDirectory: boolean;
  /** The agent's own skill folder is a link into the global directory. */
  connected: boolean;
  connectionProblem: string | null;
  /** How a connected agent's folder shows skills: real files or folder links. */
  linkStyle: "mirror" | "link" | null;
  /** Skills that are copies, because the library's drive refused hard links. */
  copiedSkills: number;
  skillCount: number;
  supportsNativeSkills: boolean;
};

export type Skill = {
  id: string;
  name: string;
  description: string;
  category: string;
  path: string;
  source: string;
  version: string | null;
  author: string | null;
  compatibility: string[];
  dependencies: string[];
  /** Tags in UASM. For a skill that is not installed yet, the tags it would get. */
  tags: string[];
};

export type Activity = {
  id: number;
  /** Seconds since 1970. */
  happenedAt: number;
  kind: string;
  detail: string;
};

export type AppState = {
  initialized: boolean;
  storagePath: string | null;
  /** The folder in the library that installed skills are saved in. */
  skillsPath: string | null;
  /** Where downloads are kept while they are reviewed. */
  downloadsPath: string;
  /** The configured library when it cannot be found, for example on an unplugged drive. */
  missingStoragePath: string | null;
  storageSizeBytes: number;
  /** Installed agents are connected to the global directory automatically. */
  autoConnect: boolean;
  agents: Agent[];
  skills: Skill[];
};

/** Bytes while downloading, files while extracting, and skills while inspecting. */
export type DownloadProgress = { phase: "download" | "extract" | "inspect"; done: number; total: number | null };

export type View = "dashboard" | "skills" | "groups" | "presets" | "health" | "projects" | "backup" | "agents" | "shortcuts" | "sources" | "security" | "mcp" | "capabilities" | "settings";

export type SkillShortcut = {
  skillId: string;
  accelerator: string;
  registered: boolean;
};

export type ShortcutSettings = {
  launcherAccelerator: string;
  launcherRegistered: boolean;
  defaultAgentId: string;
  /** Shortcuts of skills by skill ID, and of groups by "group:" and their ID. */
  skillShortcuts: SkillShortcut[];
  /** A shortcut types the command of its skill into the active app. */
  typesCommands: boolean;
  typingSupported: boolean;
  skillAgentTargets: Record<string, string>;
};

export type SkillSource = {
  id: string;
  name: string;
  url: string;
  description: string;
  category: string;
  builtIn: boolean;
};

export type GitHubAuthStatus = {
  tokenStored: boolean;
};

export type SecurityFinding = {
  category: string;
  severity: string;
  file: string;
  /** Where in the file it is, when it is in one place. */
  line: number | null;
  description: string;
};

export type SecurityReport = {
  skillId: string;
  skillName: string;
  riskLevel: string;
  findings: SecurityFinding[];
  disclaimer: string;
};

/** Whether the inspection of a library skill still says something about its files. */
export type SecurityStatus = {
  skillId: string;
  /** Seconds since 1970. */
  inspectedAt: number;
  /** The files may not be the ones that were inspected. */
  changed: boolean;
  /** The user read the findings for exactly these files. */
  reviewed: boolean;
};

export type StagedSkill = {
  skill: Skill;
  securityReport: SecurityReport;
  /** The group these skills were shared as. */
  group?: string;
};

/** A group as text: where its skills are on GitHub. */
export type ShareCode = {
  code: string;
  included: number;
  /** Skills without a known GitHub source. */
  leftOut: string[];
  /** Skills with changes that the code does not contain. */
  edited: string[];
};

/** `target` is a skill ID, or a group as it is stored for shortcuts. */
export type PickerItem = { target: string; name: string; detail: string; group: boolean; active: boolean };

export type PickerState = {
  agentName: string;
  /** Off when the agent is only the default for windows that UASM does not know. */
  recognized: boolean;
  items: PickerItem[];
};

export type BatchInstall = {
  skills: Skill[];
  /** Ids of the skills that are new in the library. */
  installed: string[];
  unchanged: number;
  failed: { path: string; name: string; error: string }[];
};

export type McpConfiguration = {
  id: string;
  label: string;
  path: string;
  servers: string[];
  serverDetails: McpServerDetail[];
  custom: boolean;
  error: string | null;
};

export type McpServerDetail = {
  name: string;
  status: string;
  tools: string[];
  permissions: string[];
  duplicate: boolean;
  compatibleAgents: string[];
  credentialStored: boolean;
  credentialVariable: string | null;
  remote: boolean;
  command: string | null;
  args: string[];
};

export type CapabilityEntry = {
  skillId: string;
  skillName: string;
  agentId: string;
  agentName: string;
  status: string;
  managed: boolean;
  /** The agent is connected to the global directory, so the skill can be switched. */
  connected: boolean;
  detail: string;
};

export type GlobalSwitchSkill = {
  folder: string;
  name: string;
  action: "add" | "same" | "replace" | "keep";
  bytes: number;
};

export type GlobalSwitchAgent = {
  agentId: string;
  agentName: string;
  ownPath: string;
  viewPath: string;
  skills: GlobalSwitchSkill[];
  otherEntries: number;
  bytes: number;
  blocked: string | null;
};

export type GlobalSwitchPlan = {
  agents: GlobalSwitchAgent[];
  librarySkills: number;
  duplicateBytes: number;
};

export type GlobalSwitchResult = {
  connected: string[];
  added: number;
  replaced: number;
  unchanged: number;
  freedBytes: number;
  backupPath: string | null;
  backupBytes: number;
  warnings: string[];
};

export type GlobalSyncReport = {
  linked: number;
  removed: number;
  adopted: number;
  repaired: number;
  copied: number;
  pending: boolean;
  problems: string[];
};

export type ActiveAgent = {
  application: string;
  agentId: string | null;
  agentName: string | null;
  project: string | null;
};

export type MarketplaceSkill = {
  id: string;
  skillId: string;
  name: string;
  /** The GitHub repository, as owner/repository. */
  source: string;
  installs: number;
};

export type SkillUpdate = {
  skillId: string;
  skillName: string;
  source: string;
  status: "current" | "update" | "error";
  detail: string;
  /** The library copy was edited after it was installed. */
  localChanges: boolean;
  /** Files that differ, each with "added", "removed" or "changed". */
  files: [string, string][];
  securityReport: SecurityReport | null;
};

export type Preset = {
  id: number;
  name: string;
  skillIds: string[];
};

export type RestoreResult = {
  state: AppState;
  restored: number;
  skipped: number;
};
