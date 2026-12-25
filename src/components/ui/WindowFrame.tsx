import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";

type Action = "close" | "minimize" | "toggleMaximize";

/** The window has no system title bar, so every screen needs these controls. */
export function WindowFrame({ onError }: { onError: (message: string) => void }) {
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    const focus = () => document.documentElement.classList.toggle("window-inactive", !document.hasFocus());
    const resize = async () => {
      try {
        setMaximized(await getCurrentWindow().isMaximized());
      } catch {
        // Only the symbol on the button depends on this.
      }
    };
    focus();
    resize();
    window.addEventListener("focus", focus);
    window.addEventListener("blur", focus);
    window.addEventListener("resize", resize);
    return () => {
      window.removeEventListener("focus", focus);
      window.removeEventListener("blur", focus);
      window.removeEventListener("resize", resize);
    };
  }, []);

  const run = async (action: Action) => {
    try {
      await getCurrentWindow()[action]();
    } catch (reason) {
      onError(String(reason));
    }
  };

  return (
    <>
      <div className="drag-strip" data-tauri-drag-region />
      <div className="window-controls" role="group" aria-label="Window">
        <button type="button" aria-label="Minimize window" title="Minimize" onClick={() => run("minimize")}><svg viewBox="0 0 10 10" aria-hidden><path d="M0 5.5h10" /></svg></button>
        <button type="button" aria-label="Maximize or restore window" title={maximized ? "Restore" : "Maximize"} onClick={() => run("toggleMaximize")}>
          <svg viewBox="0 0 10 10" aria-hidden>{maximized ? <><rect x=".5" y="2.5" width="7" height="7" rx="1.2" /><path d="M2.7.5h5.1a1.7 1.7 0 0 1 1.7 1.7v5.1" /></> : <rect x=".5" y=".5" width="9" height="9" rx="1.4" />}</svg>
        </button>
        <button type="button" className="close" aria-label="Close window" title="Close" onClick={() => run("close")}><svg viewBox="0 0 10 10" aria-hidden><path d="m.5.5 9 9m0-9-9 9" /></svg></button>
      </div>
    </>
  );
}
