import { Bot, Boxes, CloudUpload, Compass, Folder, Grid3x3, HeartPulse, Keyboard, Layers, LayoutDashboard, Server, Settings, ShieldCheck, SlidersHorizontal, type LucideIcon } from "lucide-react";
import type { View } from "../types";
import { Tile, type Colour } from "./ui/controls";

const ICONS: Record<View, [LucideIcon, Colour]> = {
  dashboard: [LayoutDashboard, "blue"],
  skills: [Layers, "indigo"],
  groups: [Boxes, "orange"],
  presets: [SlidersHorizontal, "purple"],
  projects: [Folder, "teal"],
  agents: [Bot, "blue"],
  capabilities: [Grid3x3, "orange"],
  mcp: [Server, "gray"],
  shortcuts: [Keyboard, "gray"],
  sources: [Compass, "blue"],
  health: [HeartPulse, "pink"],
  security: [ShieldCheck, "green"],
  backup: [CloudUpload, "teal"],
  settings: [Settings, "gray"],
};

export function Icon({ name, small }: { name: View; small?: boolean }) {
  const [Symbol, colour] = ICONS[name];
  return <Tile colour={colour} small={small}><Symbol /></Tile>;
}
