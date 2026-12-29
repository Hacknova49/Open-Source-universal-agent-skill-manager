import type { KeyboardEvent } from "react";

const MODIFIER_KEYS = ["Control", "Alt", "Shift", "Meta", "AltGraph"];

/** The pressed keys as UASM stores them, for example "Ctrl+Alt+K", or null for normal typing. */
export function pressedShortcut(event: Pick<KeyboardEvent, "key" | "code" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey">) {
  if (MODIFIER_KEYS.includes(event.key) || !event.code) return null;
  const functionKey = /^F\d+$/.test(event.code);
  if (!functionKey && !event.ctrlKey && !event.altKey && !event.metaKey) return null;
  // These still edit the text of the field.
  if (event.ctrlKey && !event.altKey && !event.shiftKey && !event.metaKey && ["KeyA", "KeyC", "KeyV", "KeyX", "KeyZ", "Backspace"].includes(event.code)) return null;
  const key = event.code.replace(/^(Key|Digit)/, "");
  return [event.ctrlKey && "Ctrl", event.altKey && "Alt", event.shiftKey && "Shift", event.metaKey && "Super", key].filter(Boolean).join("+");
}

type Props = { label: string; value: string; placeholder: string; onChange: (value: string) => void; onSave: () => void };

/** Takes a shortcut by pressing it, or by typing its name. */
export function ShortcutInput({ label, value, placeholder, onChange, onSave }: Props) {
  return (
    <input
      size={16}
      aria-label={label}
      title="Press the keys, or type their names"
      value={value}
      placeholder={placeholder}
      onChange={(event) => onChange(event.target.value)}
      onKeyDown={(event) => {
        const pressed = pressedShortcut(event);
        if (pressed) {
          event.preventDefault();
          event.stopPropagation();
          onChange(pressed);
        } else if (event.key === "Enter") onSave();
      }}
    />
  );
}
