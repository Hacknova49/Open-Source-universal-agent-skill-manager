import type { SecurityReport } from "../types";

export type HealthAdvice = {
  text: string;
  /** How much this lowers the score. */
  points: number;
};

export type SkillHealth = {
  skillId: string;
  skillName: string;
  /** Estimate for the name and description, which an agent reads with every message. */
  residentTokens: number;
  /** Estimate for the instructions, which an agent reads when it uses the skill. */
  bodyTokens: number;
  score: number;
  grade: "A" | "B" | "C" | "D" | "F";
  advice: HealthAdvice[];
  /** Connected agents that have this skill turned on. */
  agentIds: string[];
};

export type AgentCost = {
  agentId: string;
  agentName: string;
  skills: number;
  residentTokens: number;
  bodyTokens: number;
};

export type SkillOverlap = {
  kind: "content" | "name" | "similar";
  skillIds: string[];
  /** For "similar": words that both skills use and few others do. */
  sharedWords: string[];
};

export type HealthReport = {
  skills: SkillHealth[];
  agents: AgentCost[];
  overlaps: SkillOverlap[];
};

export type SkillDocument = {
  skillId: string;
  skillName: string;
  path: string;
  text: string;
  /** Identifies the version on disk. */
  hash: string;
  files: { name: string; bytes: number }[];
  backupPath: string | null;
  securityReport: SecurityReport | null;
  warnings: string[];
};

export type NewSkill = {
  name: string;
  description: string;
  whenToUse: string;
  instructions: string;
  category: string;
};
