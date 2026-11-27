import { useEffect, useRef, type InputHTMLAttributes } from "react";

export interface CheckboxProps extends Omit<InputHTMLAttributes<HTMLInputElement>, "type" | "onChange" | "checked"> {
  checked: boolean;
  onChange: (next: boolean) => void;
  indeterminate?: boolean;
  /** Libellé cliquable à droite (sinon passer aria-label). */
  label?: string;
}

/** Case à cocher stylée (fini les cases natives blanches) qui garde la sémantique native. */
export function Checkbox({ checked, onChange, indeterminate = false, label, className, ...rest }: CheckboxProps) {
  const ref = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (ref.current) ref.current.indeterminate = indeterminate;
  }, [indeterminate]);
  const box = <input ref={ref} type="checkbox" className="ui-check" checked={checked} aria-checked={indeterminate ? "mixed" : checked} onChange={(e) => onChange(e.target.checked)} {...rest} />;
  if (!label) return box;
  return (
    <label className={`ui-check-row${className ? ` ${className}` : ""}`}>
      {box}
      <span>{label}</span>
    </label>
  );
}
