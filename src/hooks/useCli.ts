import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { CliStatus } from "../types/cli";
import type { PartOptions } from "./partOptions";

/** The command-line tool, and the skill that teaches agents to use it. */
export function useCli({ state, view, setBusy, setError, setStatusMessage, refresh }: PartOptions) {
  const [status, setStatus] = useState<CliStatus | null>(null);
  const skills = state?.skills;

  // The companion skill can be removed or edited like any other skill.
  useEffect(() => {
    if (view !== "settings") return;
    let current = true;
    invoke<CliStatus>("get_cli_status")
      .then((loaded) => { if (current) setStatus(loaded); })
      .catch((reason) => { if (current) setError(String(reason)); });
    return () => { current = false; };
  }, [view, skills]);

  async function copyPath() {
    if (!status) return;
    setError("");
    try {
      await navigator.clipboard.writeText(status.path);
      setStatusMessage("Copied the path of the command-line tool.");
    } catch (reason) {
      setError(`Could not copy the path: ${String(reason)}`);
    }
  }

  async function addSkill() {
    setBusy("Adding the skill...");
    setError("");
    try {
      setStatus(await invoke<CliStatus>("install_cli_skill"));
      setStatusMessage("Connected agents can now manage skills through UASM.");
      await refresh();
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy("");
    }
  }

  return { status, copyPath, addSkill };
}
