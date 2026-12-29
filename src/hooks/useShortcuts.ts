import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { AppState, Preset, ShortcutSettings, ActiveAgent, View } from "../types";
import { pickDetectedAgent } from "../utils/agents";

/** How the shortcut of a group is stored; those of skills are stored under the skill ID. */
export const groupTarget = (group: Preset) => `group:${group.id}`;

type Options = {
  setView: (view: View) => void;
  state: AppState | null;
  activeAgent: ActiveAgent | null;
  setBusy: (message: string) => void;
  setError: (message: string) => void;
  setStatusMessage: (message: string) => void;
};

/** Keyboard shortcuts, target agents, and the launcher they open. */
export function useShortcuts({ setView, state, activeAgent, setBusy, setError, setStatusMessage }: Options) {
  const [shortcutSettings, setShortcutSettings] = useState<ShortcutSettings | null>(null);
  const [defaultAgentDraft, setDefaultAgentDraft] = useState("");
  const [launcherOpen, setLauncherOpen] = useState(false);
  const [launcherSkillId, setLauncherSkillId] = useState("");
  const [launcherAgentId, setLauncherAgentId] = useState("");
  const [launcherQuery, setLauncherQuery] = useState("");
  const [shortcutDrafts, setShortcutDrafts] = useState<Record<string, string>>({});
  /** The skill or group whose shortcut is being edited. */
  const [shortcutTarget, setShortcutTarget] = useState("");
  const [launcherShortcutDraft, setLauncherShortcutDraft] = useState("");

  /** Shows the shortcut of a skill or group on the Shortcuts page. */
  function editShortcut(target: string) {
    setShortcutTarget(target);
    setView("shortcuts");
  }

  async function setShortcutTyping(enabled: boolean) {
    setError("");
    try {
      setShortcutSettings(await invoke<ShortcutSettings>("set_shortcut_typing", { enabled }));
    } catch (reason) {
      setError(String(reason));
    }
  }

  function openLauncher(skillId = "") {
    setLauncherSkillId(skillId);
    setLauncherAgentId(pickDetectedAgent(state?.agents ?? [], [
      shortcutSettings?.skillAgentTargets[skillId],
      shortcutSettings?.defaultAgentId,
      activeAgent?.agentId,
    ]));
    setLauncherQuery("");
    setLauncherOpen(true);
  }

  async function saveLauncherShortcut() {
    if (!launcherShortcutDraft.trim()) return;
    setError("");
    try {
      const settings = await invoke<ShortcutSettings>("set_launcher_shortcut", { accelerator: launcherShortcutDraft });
      setShortcutSettings(settings);
      setLauncherShortcutDraft(settings.launcherAccelerator);
      setStatusMessage("Launcher shortcut updated.");
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function saveDefaultAgent(agentId: string) {
    setDefaultAgentDraft(agentId);
    setError("");
    try {
      const settings = await invoke<ShortcutSettings>("set_default_agent", { agentId });
      setShortcutSettings(settings);
      setStatusMessage("Default target agent updated.");
    } catch (reason) {
      setError(String(reason));
      setDefaultAgentDraft(shortcutSettings?.defaultAgentId ?? "");
    }
  }

  async function saveSkillAgentTarget(skillId: string, agentId: string) {
    setError("");
    try {
      setShortcutSettings(await invoke<ShortcutSettings>("set_skill_agent_target", { skillId, agentId }));
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function saveSkillShortcut(skillId: string) {
    const accelerator = shortcutDrafts[skillId]?.trim();
    if (!accelerator) return;
    setError("");
    try {
      const settings = await invoke<ShortcutSettings>("set_skill_shortcut", { skillId, accelerator });
      setShortcutSettings(settings);
      setShortcutDrafts((current) => ({ ...current, [skillId]: "" }));
      setStatusMessage(`Shortcut ${accelerator} saved.`);
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function deleteSkillShortcut(skillId: string) {
    setError("");
    try {
      const settings = await invoke<ShortcutSettings>("remove_skill_shortcut", { skillId });
      setShortcutSettings(settings);
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function copyInvocationPrompt() {
    if (!launcherSkillId || !launcherAgentId) return;
    setError("");
    setBusy("Preparing invocation...");
    try {
      const prompt = await invoke<string>("get_invocation_prompt", {
        skillId: launcherSkillId,
        agentId: launcherAgentId,
      });
      await navigator.clipboard.writeText(prompt);
      const agentName = state?.agents.find((agent) => agent.id === launcherAgentId)?.name ?? "the selected agent";
      setLauncherOpen(false);
      setStatusMessage(`Invocation prompt copied. Paste it into ${agentName}; UASM does not send it automatically.`);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  return {
    shortcutTarget,
    setShortcutTarget,
    editShortcut,
    setShortcutTyping,
    launcherOpen,
    shortcutSettings,
    setShortcutSettings,
    defaultAgentDraft,
    setDefaultAgentDraft,
    setLauncherOpen,
    launcherSkillId,
    setLauncherSkillId,
    launcherAgentId,
    setLauncherAgentId,
    launcherQuery,
    setLauncherQuery,
    shortcutDrafts,
    setShortcutDrafts,
    launcherShortcutDraft,
    setLauncherShortcutDraft,
    openLauncher,
    saveLauncherShortcut,
    saveDefaultAgent,
    saveSkillAgentTarget,
    saveSkillShortcut,
    deleteSkillShortcut,
    copyInvocationPrompt,
  };
}
