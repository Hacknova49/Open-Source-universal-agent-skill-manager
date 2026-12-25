import type { SecurityReport } from "../types";

/** A skill that was left out of the synchronization, or needs a decision. */
export type GitBackupItem = {
  /** The skill's folder in the library, such as "Design/logo". */
  skill: string;
  /** "risk" is not brought in, "secret" is not uploaded. */
  kind: "conflict" | "risk" | "secret" | "skipped";
  detail: string;
  missingHere: boolean;
  missingThere: boolean;
  /** Inspection of the version in the backup. */
  securityReport: SecurityReport | null;
};

export type GitBackupStatus = {
  gitAvailable: boolean;
  /** Null while no repository is connected. */
  url: string | null;
  automatic: boolean;
  /** Seconds since 1970. */
  lastSync: number | null;
  lastError: string | null;
  pendingChanges: number;
  items: GitBackupItem[];
};

export type GitBackupChange = {
  skill: string;
  change: "added" | "changed" | "removed";
  riskLevel: string | null;
};

export type GitBackupResult = {
  uploaded: GitBackupChange[];
  received: GitBackupChange[];
  /** Categories, tags, sources or presets. */
  detailsUploaded: boolean;
  detailsReceived: boolean;
  /** Where replaced and deleted versions are kept. */
  backupPath: string | null;
  status: GitBackupStatus;
};

export type GitBackupEntry = {
  commit: string;
  /** Seconds since 1970. */
  date: number;
  message: string;
  changes: GitBackupChange[];
};

export type GitBackupVersionSkill = {
  skill: string;
  /** Compared with the library. */
  status: "same" | "different" | "missing";
};

export type GitRestoreResult = {
  restored: string[];
  /** Not restored, because the version is rated high risk. */
  highRisk: string[];
  /** Each with the reason. */
  skipped: string[];
  backupPath: string | null;
};
