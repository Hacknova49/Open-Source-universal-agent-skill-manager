import { useEffect, useRef, type KeyboardEvent, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { X } from "lucide-react";

const FOCUSABLE = "button, input, select, textarea, summary, a[href], [tabindex='0']";

/** Open dialogs, the topmost last, so Escape closes only that one. */
const stack: symbol[] = [];

type OverlayProps = {
  label: string;
  onClose: () => void;
  size?: "medium" | "large";
  spotlight?: boolean;
  /** Off for forms, so a stray click does not discard what was typed. */
  closeOnBackdrop?: boolean;
  children: ReactNode;
};

/** The dimmed layer, focus handling and Escape that every dialog shares. */
export function Overlay({ label, onClose, size, spotlight, closeOnBackdrop = true, children }: OverlayProps) {
  const panel = useRef<HTMLElement>(null);
  const close = useRef(onClose);
  close.current = onClose;

  useEffect(() => {
    const id = Symbol();
    const previous = document.activeElement;
    stack.push(id);
    if (!panel.current?.contains(previous)) panel.current?.focus();
    const listener = (event: globalThis.KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented || stack[stack.length - 1] !== id) return;
      event.preventDefault();
      close.current();
    };
    window.addEventListener("keydown", listener);
    return () => {
      window.removeEventListener("keydown", listener);
      stack.splice(stack.indexOf(id), 1);
      if (previous instanceof HTMLElement && previous.isConnected) previous.focus();
    };
  }, []);

  const keepFocusInside = (event: KeyboardEvent) => {
    if (event.key !== "Tab" || !panel.current) return;
    const items = [...panel.current.querySelectorAll<HTMLElement>(FOCUSABLE)]
      .filter((item) => !item.matches(":disabled, [tabindex='-1']") && item.getClientRects().length > 0);
    const [first] = items;
    const last = items[items.length - 1];
    if (!first) return;
    const active = document.activeElement;
    if (event.shiftKey ? active === first || active === panel.current : active === last) {
      event.preventDefault();
      (event.shiftKey ? last : first).focus();
    }
  };

  return createPortal(
    <div
      className={spotlight ? "overlay spotlight" : "overlay"}
      role="presentation"
      onMouseDown={(event) => { if (closeOnBackdrop && event.target === event.currentTarget) onClose(); }}
    >
      <section ref={panel} className={size ? `dialog ${size}` : "dialog"} role="dialog" aria-modal="true" aria-label={label} tabIndex={-1} onKeyDown={keepFocusInside}>
        {children}
      </section>
    </div>,
    document.body,
  );
}

type DialogProps = Omit<OverlayProps, "spotlight" | "label"> & {
  label?: string;
  eyebrow?: string;
  title: string;
  closeLabel?: string;
  footer?: ReactNode;
};

export function Dialog({ label, eyebrow, title, closeLabel = "Close", footer, children, ...overlay }: DialogProps) {
  return (
    <Overlay label={label ?? title} {...overlay}>
      <div className="dialog-head">
        <div>{eyebrow && <p className="eyebrow">{eyebrow}</p>}<h2>{title}</h2></div>
        <button type="button" className="icon-button" onClick={overlay.onClose} aria-label={closeLabel}><X aria-hidden /></button>
      </div>
      <div className="dialog-body">{children}</div>
      {footer && <div className="dialog-foot">{footer}</div>}
    </Overlay>
  );
}
