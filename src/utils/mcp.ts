/** One argument per line; blank lines are ignored. */
export function parseArgs(text: string) {
  return text.split(/\r?\n/).map((arg) => arg.trim()).filter(Boolean);
}

/** Returns null when the text was not edited, so the saved arguments stay exactly as they are. */
export function changedArgs(text: string, savedText: string) {
  return text === savedText ? null : parseArgs(text);
}
