import type { KeyboardEvent } from "react";

export interface SwitchProps {
  checked: boolean;
  onChange: (next: boolean) => void;
  /** Nom accessible quand aucun <label htmlFor> ne pointe dessus. */
  label?: string;
  id?: string;
  disabled?: boolean;
}

/** Interrupteur on / off (réglage appliqué immédiatement). `role="switch"`, Espace / Entrée. */
export function Switch({ checked, onChange, label, id, disabled }: SwitchProps) {
  const onKeyDown = (e: KeyboardEvent<HTMLButtonElement>) => {
    if (e.key === "Enter") {
      e.preventDefault();
      if (!disabled) onChange(!checked);
    }
  };
  return (
    <button
      type="button"
      role="switch"
      id={id}
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      className="ui-switch"
      onClick={() => onChange(!checked)}
      onKeyDown={onKeyDown}
    >
      <span className="ui-switch-thumb" aria-hidden="true" />
    </button>
  );
}
