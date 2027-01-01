import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { confirm } from "@tauri-apps/plugin-dialog";
import type { Agent, AppState, CapabilityEntry, MarketplaceSkill, Preset, SecurityReport, ShareCode, Skill, SkillUpdate, StagedSkill, View } from "../types";

/** Presets and groups are both named sets of skills. */
export type SetKind = "preset" | "group";
export type SetDraft = { kind: SetKind; id: number | null; name: string; skillIds: string[] };

type Options = {
  state: AppState | null;
  view: View;
  setBusy: (message: string) => void;
  setError: (message: string) => void;
  setStatusMessage: (message: string) => void;
  setSkills: (skills: Skill[]) => void;
  setCapabilities: (entries: CapabilityEntry[]) => void;
  setSecurityReports: (reports: SecurityReport[]) => void;
  setStagedSkills: (skills: StagedSkill[]) => void;
};

/** Finding skills in the marketplace, updating them, grouping them, and reading them. */
export function useLibraryTools({ state, view, setBusy, setError, setStatusMessage, setSkills, setCapabilities, setSecurityReports, setStagedSkills }: Options) {
  const [marketplaceQuery, setMarketplaceQuery] = useState("");
  const [marketplaceResults, setMarketplaceResults] = useState<MarketplaceSkill[] | null>(null);
  const [skillUpdates, setSkillUpdates] = useState<SkillUpdate[] | null>(null);
  const [presets, setPresets] = useState<Preset[]>([]);
  const [groups, setGroups] = useState<Preset[]>([]);
  const [presetDraft, setPresetDraft] = useState<SetDraft | null>(null);
  const [skillDocument, setSkillDocument] = useState<{ title: string; text: string } | null>(null);
  const skills = state?.skills;
  const initialized = Boolean(state?.initialized);

  /** Runs one task with its progress text; returns whether it succeeded. */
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

  // Preset skills follow the library: skills can be removed and get new IDs when it moves.
  useEffect(() => {
    if (view !== "presets" || !initialized) return;
    let current = true;
    invoke<Preset[]>("get_presets")
      .then((loaded) => { if (current) setPresets(loaded); })
      .catch((reason) => { if (current) setError(String(reason)); });
    return () => { current = false; };
  }, [view, initialized, skills]);

  // Groups are also offered while installing skills, and in presets and projects.
  useEffect(() => {
    if (!initialized) return;
    let current = true;
    invoke<Preset[]>("get_groups")
      .then((loaded) => { if (current) setGroups(loaded); })
      .catch((reason) => { if (current) setError(String(reason)); });
    return () => { current = false; };
  }, [initialized, skills]);

  /** The group that has this name already, so that skills are added to it. */
  const groupNamed = (name: string) => groups.find((group) => group.name.toLowerCase() === name.trim().toLowerCase());

  const searchMarketplace = () => run("Searching skills.sh...", async () => {
    setMarketplaceResults(await invoke<MarketplaceSkill[]>("search_marketplace", { query: marketplaceQuery }));
  });

  const previewMarketplaceSkill = (item: MarketplaceSkill) => run(`Downloading and inspecting ${item.name}...`, async () => {
    setStagedSkills(await invoke<StagedSkill[]>("preview_marketplace_skill", { source: item.source, skillId: item.skillId }));
  });

  const checkSkillUpdates = () => run("Checking for skill updates...", async () => {
    setSkillUpdates(await invoke<SkillUpdate[]>("check_skill_updates"));
  });

  async function applySkillUpdates(updates: SkillUpdate[]) {
    const edited = updates.filter((update) => update.localChanges);
    if (edited.length > 0 && !await confirm(`Replace your edits to ${edited.map((update) => `"${update.skillName}"`).join(", ")}? Your version is kept in Backups.`)) return;
    const done: string[] = [];
    await run(updates.length === 1 ? `Updating ${updates[0].skillName}...` : `Updating ${updates.length} skills...`, async () => {
      for (const update of updates) {
        setSkills(await invoke<Skill[]>("apply_skill_update", { skillId: update.skillId, replaceLocalChanges: update.localChanges }));
        done.push(update.skillId);
      }
    });
    if (done.length === 0) return;
    setSkillUpdates((current) => current?.map((item) => done.includes(item.skillId)
      ? { ...item, status: "current", files: [], localChanges: false, securityReport: null }
      : item) ?? null);
    setStatusMessage(`Updated ${done.length} ${done.length === 1 ? "skill" : "skills"}. The replaced ${done.length === 1 ? "version is" : "versions are"} in Backups.`);
    try {
      setSecurityReports(await invoke<SecurityReport[]>("get_security_reports"));
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function savePreset() {
    if (!presetDraft) return;
    const { kind, id, name, skillIds } = presetDraft;
    const existing = kind === "group" && id === null ? groupNamed(name) : undefined;
    const saved = await run(`Saving ${kind}...`, async () => {
      if (kind === "preset") setPresets(await invoke<Preset[]>("save_preset", { id, name, skillIds }));
      else if (existing) setGroups(await invoke<Preset[]>("save_group", { id: existing.id, name: existing.name, skillIds: [...new Set([...existing.skillIds, ...skillIds])] }));
      else setGroups(await invoke<Preset[]>("save_group", { id, name, skillIds }));
    });
    if (!saved) return;
    setPresetDraft(null);
    setStatusMessage(existing ? `Added to group "${existing.name}".` : `Saved ${kind} "${name.trim()}".`);
  }

  /** `before` runs once the user agreed; a group gives its shortcut back there. */
  async function deletePreset(preset: Preset, kind: SetKind = "preset", before?: () => Promise<void>) {
    if (!await confirm(`Delete the ${kind} "${preset.name}"? Its skills stay in the library, and agents keep what is turned on.`)) return;
    await run(`Deleting ${kind}...`, async () => {
      await before?.();
      if (kind === "group") setGroups(await invoke<Preset[]>("delete_group", { id: preset.id }));
      else setPresets(await invoke<Preset[]>("delete_preset", { id: preset.id }));
    });
  }

  async function applyPreset(preset: Preset, agents: Agent[], mode: "add" | "remove" | "only", kind: SetKind = "preset") {
    const names = agents.map((agent) => agent.name).join(", ");
    if (mode === "only" && !await confirm(`Turn off every other skill for ${names}? The skills stay in the library.`)) return;
    await run(`Applying ${preset.name}...`, async () => {
      setCapabilities(await invoke<CapabilityEntry[]>(kind === "group" ? "apply_group" : "apply_preset", { id: preset.id, agentIds: agents.map((agent) => agent.id), mode }));
      setStatusMessage(mode === "remove"
        ? `Turned "${preset.name}" off for ${names}.`
        : mode === "only" ? `${names} now uses only "${preset.name}".` : `Turned "${preset.name}" on for ${names}.`);
    });
  }

  const copyShareCode = (group: Preset) => run("Preparing the share code...", async () => {
    const { code, included, leftOut, edited } = await invoke<ShareCode>("share_group", { id: group.id });
    await navigator.clipboard.writeText(code);
    const notes = [
      leftOut.length > 0 && `Left out, because they did not come from GitHub: ${leftOut.join(", ")}. Share the group as a ZIP file to include them.`,
      edited.length > 0 && `Without your edits: ${edited.join(", ")}.`,
    ].filter(Boolean);
    setStatusMessage([`Copied a share code with ${included} ${included === 1 ? "skill" : "skills"}.`, ...notes].join(" "));
  });

  const readSkill = (skill: Skill) => run(`Opening ${skill.name}...`, async () => {
    setSkillDocument({ title: skill.name, text: await invoke<string>("read_skill_document", { skillPath: skill.path }) });
  });

  return {
    marketplaceQuery,
    setMarketplaceQuery,
    marketplaceResults,
    searchMarketplace,
    previewMarketplaceSkill,
    skillUpdates,
    setSkillUpdates,
    checkSkillUpdates,
    applySkillUpdates,
    presets,
    groups,
    groupNamed,
    presetDraft,
    setPresetDraft,
    savePreset,
    deletePreset,
    applyPreset,
    copyShareCode,
    skillDocument,
    setSkillDocument,
    readSkill,
  };
}
