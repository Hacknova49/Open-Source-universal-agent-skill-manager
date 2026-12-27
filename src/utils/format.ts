import type { DownloadProgress } from "../types";

export function formatBytes(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let value = bytes / 1024;
  let unitIndex = 0;
  while (value >= 1024 && unitIndex < units.length - 1) {
    value /= 1024;
    unitIndex += 1;
  }
  return `${value.toFixed(1)} ${units[unitIndex]}`;
}

export function describeProgress({ phase, done, total }: DownloadProgress) {
  if (phase === "download") {
    // GitHub often does not say how large an archive is.
    return total ? `${formatBytes(done)} of ${formatBytes(total)} downloaded (${Math.floor(done / total * 100)}%)` : `${formatBytes(done)} downloaded`;
  }
  const [action, things] = phase === "extract" ? ["Extracting", "files"] : ["Inspecting", "skills"];
  return `${action} ${done.toLocaleString()} of ${(total ?? done).toLocaleString()} ${things}`;
}

export function exportFileName(skillNames: string[]) {
  return skillNames.length === 1
    ? `${skillNames[0].replace(/[\\/:*?"<>|]/g, "-")}.zip`
    : `${skillNames.length}-skills.zip`;
}
