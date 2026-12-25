import type { View } from "../types";

const paths: Record<View, string> = {
  dashboard: "M3 3h7v9H3zM14 3h7v5h-7zM14 12h7v9h-7zM3 16h7v5H3z",
  skills: "M12 3l9 5-9 5-9-5zM3 12.5l9 5 9-5M3 17l9 5 9-5",
  presets: "M4 6h2M10 6h10M4 12h2M10 12h10M4 18h2M10 18h10",
  health: "M3 12h4l3-8 4 16 3-8h4",
  projects: "M3 6h7l2 2h9v11H3zM3 11h18",
  backup: "M7 18a4 4 0 0 1-.5-8A6 6 0 0 1 18 9a4.5 4.5 0 0 1 0 9M12 20v-8M9 15l3-3 3 3",
  agents: "M5 8h14v11H5zM12 8V4M9 13v2M15 13v2M2 13v3M22 13v3",
  shortcuts: "M2 6h20v12H2zM6 10h.01M10 10h.01M14 10h.01M18 10h.01M7 14h10",
  sources: "M12 3v12M7 10l5 5 5-5M4 20h16",
  security: "M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6zM9 12l2 2 4-4",
  mcp: "M3 4h18v6H3zM3 14h18v6H3zM7 7h.01M7 17h.01",
  capabilities: "M3 4h18v16H3zM3 10h18M9 4v16",
  settings: "M4 7h10M18 7h2M4 17h2M10 17h10M14 4.5v5M6 14.5v5",
};

export function Icon({ name }: { name: View }) {
  return (
    <svg className="icon" viewBox="0 0 24 24" aria-hidden="true">
      <path d={paths[name]} />
    </svg>
  );
}
