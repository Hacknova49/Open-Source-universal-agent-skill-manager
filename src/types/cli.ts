export type CliStatus = {
  /** The program for coding agents and scripts, next to the app. */
  path: string;
  exists: boolean;
  /** The skill that teaches agents to use it. "other" is a different skill of the user with the same name. */
  skill: "missing" | "current" | "outdated" | "other" | "unavailable";
};
