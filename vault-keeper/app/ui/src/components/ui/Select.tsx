// Liste déroulante en verre (remplace les <select> natifs). Bouton déclencheur + listbox en portail,
// ancrée sous le bouton (au-dessus si la place manque). Clavier : ↑/↓ ouvrent et déplacent,
// Entrée / Espace choisissent, Échap / Tab ferment, Début / Fin, saisie d'une lettre = saut.
import { useCallback, useEffect, useId, useLayoutEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { place } from "./anchor";
import { useEscape } from "./overlay";

export interface SelectOption<T extends string> {
  value: T;
  label: string;
  /** Précision courte affichée à droite dans la liste. */
  hint?: ReactNode;
  disabled?: boolean;
}

export interface SelectProps<T extends string> {
  value: T | null;
  options: readonly SelectOption<T>[];
  onChange: (value: T) => void;
  /** Nom accessible (sinon passer `labelledBy`). */
  label?: string;
  labelledBy?: string;
  id?: string;
  placeholder?: string;
  disabled?: boolean;
  className?: string;
}

/** Index suivant activable dans `dir` (±1), en bouclant ; -1 si aucune option activable. */
export function nextEnabled(opts: readonly { disabled?: boolean }[], from: number, dir: 1 | -1): number {
  const n = opts.length;
  for (let k = 1; k <= n; k++) {
    const i = (((from + dir * k) % n) + n) % n;
    if (!opts[i].disabled) return i;
  }
  return -1;
}

/** Première option activable dont le libellé commence par `ch` après `from` (saut au clavier). */
export function typeahead(opts: readonly { label: string; disabled?: boolean }[], from: number, ch: string): number {
  const c = ch.toLocaleLowerCase();
  const n = opts.length;
  for (let k = 1; k <= n; k++) {
    const i = (from + k) % n;
    if (!opts[i].disabled && opts[i].label.toLocaleLowerCase().startsWith(c)) return i;
  }
  return -1;
}

export function Select<T extends string>({ value, options, onChange, label, labelledBy, id, placeholder = "Choisir…", disabled, className }: SelectProps<T>) {
  const autoId = useId();
  const listId = `${autoId}-list`;
  const optId = (i: number) => `${autoId}-opt-${i}`;
  const btnRef = useRef<HTMLButtonElement>(null);
  const listRef = useRef<HTMLUListElement>(null);
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(-1);
  const [pos, setPos] = useState<{ top: number; left: number; width: number } | null>(null);
  const selected = options.findIndex((o) => o.value === value);

  const openAt = (i: number) => {
    if (disabled || options.length === 0) return;
    setActive(i >= 0 && !options[i]?.disabled ? i : nextEnabled(options, -1, 1));
    setOpen(true);
  };
  const close = useCallback((refocus: boolean) => {
    setOpen(false);
    setPos(null);
    if (refocus) btnRef.current?.focus();
  }, []);
  const choose = (i: number) => {
    const o = options[i];
    if (!o || o.disabled) return;
    onChange(o.value);
    close(true);
  };
  useEscape(open, () => close(true));

  const reposition = useCallback(() => {
    const b = btnRef.current;
    const l = listRef.current;
    if (!b || !l) return;
    const r = b.getBoundingClientRect();
    const width = Math.max(r.width, 160);
    const p = place({ top: r.top, left: r.left, width: r.width, height: r.height }, { width, height: l.offsetHeight }, { width: window.innerWidth, height: window.innerHeight }, "bottom", 4, "start");
    setPos({ top: p.top, left: p.left, width });
  }, []);

  useLayoutEffect(() => {
    if (!open) return;
    reposition();
    listRef.current?.focus();
    window.addEventListener("scroll", reposition, true);
    window.addEventListener("resize", reposition);
    return () => {
      window.removeEventListener("scroll", reposition, true);
      window.removeEventListener("resize", reposition);
    };
  }, [open, reposition]);

  // clic hors du bouton et de la liste : fermeture sans reprendre le focus
  useEffect(() => {
    if (!open) return;
    const onDown = (e: PointerEvent) => {
      const t = e.target as Node;
      if (!btnRef.current?.contains(t) && !listRef.current?.contains(t)) close(false);
    };
    document.addEventListener("pointerdown", onDown, true);
    return () => document.removeEventListener("pointerdown", onDown, true);
  }, [open, close]);

  useEffect(() => {
    if (open && active >= 0) document.getElementById(`${autoId}-opt-${active}`)?.scrollIntoView?.({ block: "nearest" });
  }, [open, active, autoId]);

  const onButtonKey = (e: KeyboardEvent<HTMLButtonElement>) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      openAt(selected >= 0 ? selected : e.key === "ArrowUp" ? nextEnabled(options, 0, -1) : -1);
    } else if (e.key.length === 1 && e.key !== " ") {
      const i = typeahead(options, selected, e.key);
      if (i >= 0) onChange(options[i].value);
    }
  };

  const onListKey = (e: KeyboardEvent<HTMLUListElement>) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      setActive((a) => nextEnabled(options, a, e.key === "ArrowDown" ? 1 : -1));
    } else if (e.key === "Home" || e.key === "End") {
      e.preventDefault();
      setActive(e.key === "Home" ? nextEnabled(options, -1, 1) : nextEnabled(options, 0, -1));
    } else if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      choose(active);
    } else if (e.key === "Tab") {
      close(false);
    } else if (e.key.length === 1) {
      const i = typeahead(options, active, e.key);
      if (i >= 0) setActive(i);
    }
  };

  const current = selected >= 0 ? options[selected] : null;
  return (
    <>
      <button
        ref={btnRef}
        type="button"
        id={id}
        className={`ui-select${open ? " open" : ""}${className ? ` ${className}` : ""}`}
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={open ? listId : undefined}
        aria-label={label}
        aria-labelledby={labelledBy}
        disabled={disabled}
        onClick={() => (open ? close(true) : openAt(selected))}
        onKeyDown={onButtonKey}
      >
        <span className={current ? "ui-select-value" : "ui-select-placeholder"}>{current ? current.label : placeholder}</span>
        <svg className="ui-select-chev" width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
          <path d="M3 4.5 6 7.5 9 4.5" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      </button>
      {open &&
        createPortal(
          <ul
            ref={listRef}
            id={listId}
            role="listbox"
            tabIndex={-1}
            aria-label={label}
            aria-labelledby={labelledBy}
            aria-activedescendant={active >= 0 ? optId(active) : undefined}
            className="ui-listbox glass-1"
            style={pos ? { top: pos.top, left: pos.left, minWidth: pos.width } : { top: -9999, left: -9999, visibility: "hidden" }}
            onKeyDown={onListKey}
          >
            {options.map((o, i) => (
              <li
                key={o.value}
                id={optId(i)}
                role="option"
                aria-selected={i === selected}
                aria-disabled={o.disabled || undefined}
                className={`ui-option${i === active ? " active" : ""}${i === selected ? " selected" : ""}`}
                onPointerMove={() => !o.disabled && setActive(i)}
                onClick={() => choose(i)}
              >
                <span className="ui-option-check" aria-hidden="true">
                  {i === selected ? "✓" : ""}
                </span>
                <span className="ui-option-label">{o.label}</span>
                {o.hint && <span className="ui-option-hint">{o.hint}</span>}
              </li>
            ))}
          </ul>,
          document.body,
        )}
    </>
  );
}
