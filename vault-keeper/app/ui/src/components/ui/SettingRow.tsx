import type { ReactNode } from "react";

export interface SettingRowProps {
  label: ReactNode;
  description?: ReactNode;
  /** id du contrôle : le libellé devient un <label htmlFor>. */
  htmlFor?: string;
  children: ReactNode;
}

/** Ligne de réglage façon Réglages macOS : libellé + description à gauche, contrôle à droite. */
export function SettingRow({ label, description, htmlFor, children }: SettingRowProps) {
  return (
    <div className="ui-setting">
      <div className="ui-setting-text">
        {htmlFor ? (
          <label className="ui-setting-label" htmlFor={htmlFor}>
            {label}
          </label>
        ) : (
          <span className="ui-setting-label">{label}</span>
        )}
        {description && <p className="ui-setting-desc">{description}</p>}
      </div>
      <div className="ui-setting-control">{children}</div>
    </div>
  );
}
