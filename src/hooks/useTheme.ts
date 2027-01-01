import { useSyncExternalStore } from "react";

export type Theme = "system" | "light" | "dark";

const KEY = "uasm-theme";
const listeners = new Set<() => void>();
// Not available in tests.
const system = typeof window.matchMedia === "function" ? window.matchMedia("(prefers-color-scheme: dark)") : null;

function saved(): Theme {
  try {
    const value = localStorage.getItem(KEY);
    return value === "light" || value === "dark" ? value : "system";
  } catch {
    return "system";
  }
}

let theme = saved();
const isDark = () => theme === "dark" || (theme === "system" && Boolean(system?.matches));

function apply() {
  document.documentElement.dataset.theme = isDark() ? "dark" : "light";
  listeners.forEach((listener) => listener());
}

function setTheme(value: Theme) {
  theme = value;
  try {
    localStorage.setItem(KEY, value);
  } catch {
    // The choice then lasts until UASM closes.
  }
  apply();
}

const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => { listeners.delete(listener); };
};

system?.addEventListener("change", apply);
// The skill picker is a window of its own and follows the choice made in the main window.
window.addEventListener("storage", (event) => {
  if (event.key !== KEY) return;
  theme = saved();
  apply();
});
apply();

export function useTheme() {
  return {
    theme: useSyncExternalStore(subscribe, () => theme),
    dark: useSyncExternalStore(subscribe, isDark),
    setTheme,
  };
}
