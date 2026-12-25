import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { confirm } from "@tauri-apps/plugin-dialog";
import type { HealthReport, NewSkill, SkillDocument } from "../types/health";
import type { PartOptions } from "./partOptions";

const EMPTY_SKILL: NewSkill = { name: "", description: "", whenToUse: "", instructions: "", category: "" };

/** Advice about the library, creating skills, and editing their instructions. */
export function useHealth({ state, view, setBusy, setError, setStatusMessage, refresh }: PartOptions) {
  const [report, setReport] = useState<HealthReport | null>(null);
  const [newSkill, setNewSkill] = useState<NewSkill | null>(null);
  const [skillDocument, setSkillDocument] = useState<SkillDocument | null>(null);
  const [draft, setDraft] = useState("");
  /** Shown inside the open dialog, which covers the window's own messages. */
  const [dialogError, setDialogError] = useState("");
  const skills = state?.skills;
  const initialized = Boolean(state?.initialized);
  const unsaved = skillDocument !== null && draft !== skillDocument.text;

  // Every change of the library or of an agent's skills loads a new list of skills.
  useEffect(() => {
    if (view !== "health" || !initialized) return;
    let current = true;
    invoke<HealthReport>("get_skill_health")
      .then((loaded) => { if (current) setReport(loaded); })
      .catch((reason) => { if (current) setError(String(reason)); });
    return () => { current = false; };
  }, [view, initialized, skills]);

  /** Runs one task of a dialog; its error is shown in the dialog. */
  async function run(message: string, task: () => Promise<void>) {
    setBusy(message);
    setDialogError("");
    try {
      await task();
    } catch (reason) {
      setDialogError(String(reason));
    } finally {
      setBusy("");
    }
  }

  function show(opened: SkillDocument) {
    setSkillDocument(opened);
    setDraft(opened.text);
    if (opened.warnings.length > 0) setDialogError(opened.warnings.join("\n"));
  }

  const discardAllowed = async () => !unsaved || confirm("Discard your unsaved changes?");

  async function openEditor(skillId: string, name: string) {
    setBusy(`Opening ${name}...`);
    setError("");
    setDialogError("");
    try {
      show(await invoke<SkillDocument>("open_skill_document", { skillId }));
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  async function reloadEditor() {
    if (!skillDocument || !await discardAllowed()) return;
    await run(`Opening ${skillDocument.skillName}...`, async () => {
      show(await invoke<SkillDocument>("open_skill_document", { skillId: skillDocument.skillId }));
    });
  }

  async function closeEditor() {
    if (!await discardAllowed()) return;
    setSkillDocument(null);
    setDialogError("");
  }

  const riskNote = (saved: SkillDocument) => saved.securityReport && saved.securityReport.riskLevel !== "low"
    ? ` Inspection: ${saved.securityReport.riskLevel} risk; see Security.`
    : "";

  /** The change is saved already, so a failed refresh is not reported as a failed save. */
  const refreshLibrary = () => refresh().catch((reason) => setError(String(reason)));

  async function saveEditor() {
    if (!skillDocument || !unsaved) return;
    await run(`Saving ${skillDocument.skillName}...`, async () => {
      const saved = await invoke<SkillDocument>("save_skill_document", {
        skillId: skillDocument.skillId, text: draft, hash: skillDocument.hash,
      });
      show(saved);
      setStatusMessage(`Saved "${saved.skillName}". The old version is in Backups.${riskNote(saved)}`);
      await refreshLibrary();
    });
  }

  function startNewSkill() {
    setDialogError("");
    setNewSkill(EMPTY_SKILL);
  }

  async function cancelNewSkill() {
    const typed = newSkill !== null && Object.values(newSkill).some((value) => value.trim() !== "");
    if (typed && !await confirm("Discard this new skill?")) return;
    setNewSkill(null);
    setDialogError("");
  }

  async function createSkill() {
    if (!newSkill) return;
    await run("Creating skill...", async () => {
      const created = await invoke<SkillDocument>("create_skill", { ...newSkill });
      setNewSkill(null);
      // Opened at once, so the steps can be written or checked.
      show(created);
      setStatusMessage(`Created "${created.skillName}" in the library.${riskNote(created)}`);
      await refreshLibrary();
    });
  }

  return {
    report,
    newSkill,
    setNewSkill,
    startNewSkill,
    cancelNewSkill,
    createSkill,
    skillDocument,
    draft,
    setDraft,
    unsaved,
    dialogError,
    openEditor,
    reloadEditor,
    closeEditor,
    saveEditor,
  };
}
