import type { ReactNode } from "react";
import { Info } from "lucide-react";

/** Keeps an explanation out of the way until someone asks for it. */
export function Hint({ label, children }: { label: string; children: ReactNode }) {
  return (
    <details
      className="hint"
      onBlur={(event) => { if (!event.currentTarget.contains(event.relatedTarget)) event.currentTarget.open = false; }}
      onKeyDown={(event) => { if (event.key === "Escape") event.currentTarget.open = false; }}
    >
      <summary aria-label={`About ${label}`} title={`About ${label}`}><Info aria-hidden /></summary>
      <div tabIndex={-1}>{children}</div>
    </details>
  );
}
