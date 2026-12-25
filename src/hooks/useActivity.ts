import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Activity } from "../types";
import type { PartOptions } from "./partOptions";

/** The log of what UASM changed, for the dashboard. */
export function useActivity({ state, view, setError }: PartOptions) {
  const [activity, setActivity] = useState<Activity[]>([]);
  const initialized = Boolean(state?.initialized);

  useEffect(() => {
    if (!initialized || view !== "dashboard") return;
    let current = true;
    invoke<Activity[]>("get_activity", { limit: 8 })
      .then((loaded) => { if (current) setActivity(loaded); })
      .catch((reason) => { if (current) setError(String(reason)); });
    return () => { current = false; };
  }, [initialized, view, state]);

  return { activity };
}
