import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { Ellipsis } from "lucide-react";

export type MenuItem = { label: string; run: () => void; danger?: boolean; title?: string; disabled?: boolean };

type Props = {
  label: string;
  items: (MenuItem | false)[];
  disabled?: boolean;
  className?: string;
  icon?: ReactNode;
};

/** A button that opens a menu. Destructive items are set apart at the end by a line. */
export function Menu({ label, items, disabled, className = "icon-button", icon = <Ellipsis aria-hidden /> }: Props) {
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const shown = items.filter((item): item is MenuItem => item !== false);

  useLayoutEffect(() => {
    if (!open || !button.current || !list.current) return;
    const anchor = button.current.getBoundingClientRect();
    const { offsetWidth: width, offsetHeight: height, style } = list.current;
    const below = anchor.bottom + 4;
    const fitsBelow = below + height <= window.innerHeight - 8;
    style.left = `${Math.max(8, Math.min(anchor.right - width, window.innerWidth - width - 8))}px`;
    style.top = `${Math.max(8, fitsBelow ? below : anchor.top - height - 4)}px`;
    style.transformOrigin = fitsBelow ? "top right" : "bottom right";
    list.current.querySelector<HTMLElement>("button:not(:disabled)")?.focus();
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const dismiss = (event: Event) => {
      if (event.target instanceof Node && (list.current?.contains(event.target) || button.current?.contains(event.target))) return;
      setOpen(false);
    };
    const close = () => setOpen(false);
    window.addEventListener("mousedown", dismiss);
    window.addEventListener("scroll", dismiss, true);
    window.addEventListener("resize", close);
    window.addEventListener("blur", close);
    return () => {
      window.removeEventListener("mousedown", dismiss);
      window.removeEventListener("scroll", dismiss, true);
      window.removeEventListener("resize", close);
      window.removeEventListener("blur", close);
    };
  }, [open]);

  const onKeyDown = (event: KeyboardEvent) => {
    const choices = [...(list.current?.querySelectorAll<HTMLElement>("button:not(:disabled)") ?? [])];
    const index = choices.indexOf(document.activeElement as HTMLElement);
    if (event.key === "ArrowDown") choices[(index + 1) % choices.length]?.focus();
    else if (event.key === "ArrowUp") choices[(index - 1 + choices.length) % choices.length]?.focus();
    else if (event.key === "Home") choices[0]?.focus();
    else if (event.key === "End") choices[choices.length - 1]?.focus();
    else if (event.key === "Escape" || event.key === "Tab") {
      setOpen(false);
      button.current?.focus();
    } else return;
    event.preventDefault();
  };

  return (
    <>
      <button type="button" ref={button} className={className} aria-label={label} title={label} aria-haspopup="menu" aria-expanded={open} disabled={disabled} onClick={() => setOpen(!open)}>{icon}</button>
      {open && createPortal(
        <div className="menu" role="menu" aria-label={label} ref={list} onKeyDown={onKeyDown}>
          {shown.map((item, index) => (
            <div key={item.label} role="none">
              {item.danger && index > 0 && !shown[index - 1].danger && <hr />}
              <button
                type="button"
                role="menuitem"
                tabIndex={-1}
                title={item.title}
                disabled={item.disabled}
                className={item.danger ? "danger" : undefined}
                onMouseEnter={(event) => event.currentTarget.focus()}
                onClick={() => {
                  setOpen(false);
                  button.current?.focus();
                  item.run();
                }}
              >
                {item.label}
              </button>
            </div>
          ))}
        </div>,
        document.body,
      )}
    </>
  );
}
