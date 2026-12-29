import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { confirm } from "@tauri-apps/plugin-dialog";
import type { Agent, AppState, CapabilityEntry, SecurityReport, SecurityStatus, Skill, View } from "../types";

type Options = {
  state: AppState | null;
  view: View;
  connectedAgents: Agent[];
  capabilities: CapabilityEntry[];
  setBusy: (message: string) => void;
  setError: (message: string) => void;
  setStatusMessage: (message: string) => void;
  setCapabilities: (entries: CapabilityEntry[]) => void;
};

/** Inspecting skills, and what the user decided about the findings. */
export function useSecurity({ state, view, connectedAgents, capabilities, setBusy, setError, setStatusMessage, setCapabilities }: Options) {
  const [securityReports, setSecurityReports] = useState<SecurityReport[]>([]);
  const [activeSecurityReport, setActiveSecurityReport] = useState<SecurityReport | null>(null);
  /** Null until the files were compared with what was inspected. */
  const [securityStatus, setSecurityStatus] = useState<SecurityStatus[] | null>(null);
  const skills = state?.skills;
  const initialized = Boolean(state?.initialized);
  const statusOf = (skillId: string) => securityStatus?.find((item) => item.skillId === skillId);

  // Reads every file of the library, so only while its result is shown.
  useEffect(() => {
    if (view !== "security" || !initialized) return;
    let current = true;
    invoke<SecurityStatus[]>("get_security_status")
      .then((loaded) => { if (current) setSecurityStatus(loaded); })
      .catch((reason) => {
        if (!current) return;
        setSecurityStatus([]);
        setError(String(reason));
      });
    return () => { current = false; };
  }, [view, initialized, skills]);

  async function run(message: string, task: () => Promise<void>) {
    setBusy(message);
    setError("");
    try {
      await task();
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  const inspectSkill = (skill: Skill) => run(`Inspecting ${skill.name}...`, async () => {
    const report = await invoke<SecurityReport>("inspect_skill", { skillId: skill.id });
    setSecurityReports((current) => [...current.filter((item) => item.skillId !== report.skillId), report]);
    setActiveSecurityReport(report);
    setSecurityStatus(await invoke<SecurityStatus[]>("get_security_status"));
  });

  const inspectAllSkills = () => run("Inspecting all skills...", async () => {
    const result = await invoke<{ reports: SecurityReport[]; failed: string[] }>("inspect_all_skills");
    const done = new Set(result.reports.map((report) => report.skillId));
    setSecurityReports((current) => [...current.filter((item) => !done.has(item.skillId)), ...result.reports]);
    setSecurityStatus(await invoke<SecurityStatus[]>("get_security_status"));
    const high = result.reports.filter((report) => report.riskLevel === "high").length;
    setStatusMessage(`Inspected ${result.reports.length} ${result.reports.length === 1 ? "skill" : "skills"}; ${high} with high risk.`);
    if (result.failed.length > 0) setError(`Not inspected:\n${result.failed.join("\n")}`);
  });

  const markReviewed = (skillId: string, reviewed: boolean) => run("Saving...", async () => {
    setSecurityStatus(await invoke<SecurityStatus[]>("set_security_review", { skillId, reviewed }));
  });

  /** The connected agents that have the skill turned on. */
  const agentsUsing = (skillId: string) => connectedAgents.filter((agent) =>
    capabilities.some((entry) => entry.skillId === skillId && entry.agentId === agent.id && entry.status === "enabled"));

  async function turnOffEverywhere(skillId: string, name: string) {
    const using = agentsUsing(skillId);
    const names = using.map((agent) => agent.name).join(", ");
    if (using.length === 0 || !await confirm(`Turn off "${name}" for ${names}? The skill stays in the library.`)) return;
    await run(`Turning off ${name}...`, async () => {
      for (const agent of using) {
        setCapabilities(await invoke<CapabilityEntry[]>("set_global_skill_enabled", { agentId: agent.id, skillId, enabled: false }));
      }
      setStatusMessage(`Turned "${name}" off for ${names}.`);
    });
  }

  return {
    securityReports,
    setSecurityReports,
    activeSecurityReport,
    setActiveSecurityReport,
    securityStatus,
    statusOf,
    inspectSkill,
    inspectAllSkills,
    markReviewed,
    agentsUsing,
    turnOffEverywhere,
  };
}
