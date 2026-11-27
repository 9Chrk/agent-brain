import { useRef, type KeyboardEvent, type ReactNode } from "react";

export interface TabItem<T extends string> {
  id: T;
  label: ReactNode;
  /** Compteur à droite du libellé (masqué à 0). */
  count?: number;
  disabled?: boolean;
}

export interface TabsProps<T extends string> {
  items: readonly TabItem<T>[];
  value: T;
  onChange: (id: T) => void;
  /** Nom accessible de la liste d'onglets. */
  label: string;
  /** Préfixe des ids : onglet `${idBase}-tab-${id}`, panneau `${idBase}-panel-${id}` (voir tabPanelProps). */
  idBase: string;
  size?: "sm" | "md";
}

/** Attributs à poser sur le panneau associé à un onglet. */
export function tabPanelProps(idBase: string, id: string) {
  return { id: `${idBase}-panel-${id}`, role: "tabpanel" as const, "aria-labelledby": `${idBase}-tab-${id}`, tabIndex: 0 };
}

/** Onglets segmentés (`role=tablist`), focus itinérant : ←/→, Début/Fin. Activation immédiate. */
export function Tabs<T extends string>({ items, value, onChange, label, idBase, size = "md" }: TabsProps<T>) {
  const refs = useRef(new Map<string, HTMLButtonElement>());
  const enabled = items.filter((t) => !t.disabled);
  const move = (e: KeyboardEvent, from: T) => {
    const i = enabled.findIndex((t) => t.id === from);
    let next: number | null = null;
    if (e.key === "ArrowRight") next = (i + 1) % enabled.length;
    else if (e.key === "ArrowLeft") next = (i - 1 + enabled.length) % enabled.length;
    else if (e.key === "Home") next = 0;
    else if (e.key === "End") next = enabled.length - 1;
    if (next === null) return;
    e.preventDefault();
    const id = enabled[next].id;
    onChange(id);
    refs.current.get(id)?.focus();
  };
  return (
    <div role="tablist" aria-label={label} className={`ui-tabs ui-tabs-${size}`}>
      {items.map((t) => {
        const on = t.id === value;
        return (
          <button
            key={t.id}
            ref={(el) => {
              if (el) refs.current.set(t.id, el);
              else refs.current.delete(t.id);
            }}
            type="button"
            role="tab"
            id={`${idBase}-tab-${t.id}`}
            aria-selected={on}
            aria-controls={`${idBase}-panel-${t.id}`}
            tabIndex={on ? 0 : -1}
            disabled={t.disabled}
            className={`ui-tab${on ? " on" : ""}`}
            onClick={() => onChange(t.id)}
            onKeyDown={(e) => move(e, t.id)}
          >
            {t.label}
            {t.count !== undefined && t.count > 0 && <span className="ui-tab-count num">{t.count}</span>}
          </button>
        );
      })}
    </div>
  );
}
