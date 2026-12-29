import type { CSSProperties, InputHTMLAttributes, ReactNode } from "react";
import { CircleAlert, Search, X } from "lucide-react";

/** Pairs of gradient colours in the style of app icons. White text stays readable on each of them. */
const COLOURS = {
  blue: ["#3d9bff", "#0064d6"],
  indigo: ["#7d7aff", "#4a45c4"],
  purple: ["#c06cf0", "#8a36bd"],
  pink: ["#ff5c86", "#cf1f52"],
  orange: ["#ff9a3d", "#d65f00"],
  green: ["#3ecb62", "#1c8a3c"],
  teal: ["#35b8c9", "#127b8c"],
  gray: ["#96969c", "#66666c"],
} as const;

export type Colour = keyof typeof COLOURS;

export function Tile({ colour, small, children }: { colour: Colour; small?: boolean; children: ReactNode }) {
  const [from, to] = COLOURS[colour];
  return <span className={small ? "tile small" : "tile"} style={{ "--from": from, "--to": to } as CSSProperties} aria-hidden="true">{children}</span>;
}

/** Always the same colour for the same name. */
function colourOf(name: string, colours = Object.keys(COLOURS) as Colour[]) {
  const hash = [...name].reduce((total, letter) => (total * 31 + letter.charCodeAt(0)) >>> 0, 7);
  return colours[hash % colours.length];
}

/** The first letter of an agent, preset or source without a logo. */
export function Monogram({ name }: { name: string }) {
  return <Tile colour={colourOf(name)}>{name.charAt(0).toUpperCase()}</Tile>;
}

const DOT_LABELS = { on: "Active", some: "Partly active", off: "Not active" };

/** Green when an agent can use the skill, half green for a group that is partly on, else gray. */
export function StateDot({ state }: { state: keyof typeof DOT_LABELS }) {
  return <span className={`skill-dot ${state}`} role="img" aria-label={DOT_LABELS[state]} title={DOT_LABELS[state]} />;
}

/** The dot in front of a skill's name. */
export function SkillDot({ active }: { active: boolean }) {
  return <StateDot state={active ? "on" : "off"} />;
}

/** Without gray, which looks like a tag that is off. */
const TAG_COLOURS: Colour[] = ["blue", "indigo", "purple", "pink", "orange", "green", "teal"];

/** The class that colours a tag, the same for upper and lower case. */
export const tagColour = (tag: string) => `tag-${colourOf(tag.toLowerCase(), TAG_COLOURS)}`;

type SwitchProps = { label: string; checked: boolean; disabled?: boolean; onChange: (checked: boolean) => void };

export function Switch({ label, checked, disabled, onChange }: SwitchProps) {
  return <input type="checkbox" role="switch" className="switch" aria-label={label} checked={checked} disabled={disabled} onChange={(event) => onChange(event.target.checked)} />;
}

type SegmentedProps<Value extends string> = {
  label: string;
  value: Value;
  options: { value: Value; label: ReactNode }[];
  onChange: (value: Value) => void;
};

export function Segmented<Value extends string>({ label, value, options, onChange }: SegmentedProps<Value>) {
  const index = options.findIndex((option) => option.value === value);
  return (
    <div className="segmented" role="group" aria-label={label} style={{ "--count": options.length, "--index": index } as CSSProperties}>
      {options.map((option) => (
        <button type="button" key={option.value} aria-pressed={option.value === value} onClick={() => onChange(option.value)}>{option.label}</button>
      ))}
    </div>
  );
}

export function SearchField(props: Omit<InputHTMLAttributes<HTMLInputElement>, "type" | "className">) {
  return <div className="search-field"><Search aria-hidden /><input {...props} /></div>;
}

export function Spinner() {
  return <span className="spinner" aria-hidden="true">{Array.from({ length: 8 }, (_, index) => <i key={index} style={{ "--i": index } as CSSProperties} />)}</span>;
}

export function Alert({ children, onDismiss }: { children: ReactNode; onDismiss?: () => void }) {
  return (
    <div className="alert" role="alert">
      <CircleAlert aria-hidden />
      <span>{children}</span>
      {onDismiss && <button type="button" className="icon-button" aria-label="Dismiss error" onClick={onDismiss}><X aria-hidden /></button>}
    </div>
  );
}
