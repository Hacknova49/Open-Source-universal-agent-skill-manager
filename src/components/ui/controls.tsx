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

/** The first letter of a skill or agent, always in the same colour for the same name. */
export function Monogram({ name }: { name: string }) {
  const colours = Object.keys(COLOURS) as Colour[];
  const hash = [...name].reduce((total, letter) => (total * 31 + letter.charCodeAt(0)) >>> 0, 7);
  return <Tile colour={colours[hash % colours.length]}>{name.charAt(0).toUpperCase()}</Tile>;
}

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
