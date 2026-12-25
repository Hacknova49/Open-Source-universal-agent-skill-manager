import type { AppState, View } from "../types";

/** What each feature's own hook gets from the window. */
export type PartOptions = {
  state: AppState | null;
  view: View;
  setBusy: (message: string) => void;
  setError: (message: string) => void;
  setStatusMessage: (message: string) => void;
  refresh: () => Promise<void>;
};
