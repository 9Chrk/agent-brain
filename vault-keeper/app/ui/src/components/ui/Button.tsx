import { forwardRef, type ButtonHTMLAttributes, type ReactNode } from "react";
import { Tooltip } from "./Tooltip";

export type ButtonVariant = "primary" | "secondary" | "ghost" | "danger";
export type ButtonSize = "sm" | "md" | "lg";

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
  size?: ButtonSize;
  /** Icône à gauche du libellé (décorative). */
  icon?: ReactNode;
}

const VARIANT: Record<ButtonVariant, string> = { primary: " btn-primary", secondary: "", ghost: " btn-ghost", danger: " btn-danger" };
const SIZE: Record<ButtonSize, string> = { sm: " btn-sm", md: "", lg: " btn-lg" };

/** Bouton texte. `primary` = action principale de l'écran (accent violet, une seule par vue). */
export const Button = forwardRef<HTMLButtonElement, ButtonProps>(function Button({ variant = "secondary", size = "md", icon, className, type = "button", children, ...rest }, ref) {
  return (
    <button ref={ref} type={type} className={`btn${VARIANT[variant]}${SIZE[size]}${className ? ` ${className}` : ""}`} {...rest}>
      {icon && (
        <span className="btn-icon" aria-hidden="true">
          {icon}
        </span>
      )}
      {children}
    </button>
  );
});

export interface IconButtonProps extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, "children" | "title"> {
  /** Nom accessible ET texte de l'info-bulle (obligatoire : un bouton icône n'a pas de libellé visible). */
  label: string;
  icon: ReactNode;
  shortcut?: string;
  variant?: "ghost" | "danger";
  size?: "sm" | "md";
}

/** Bouton icône carré, toujours accompagné d'une info-bulle ancrée. */
export function IconButton({ label, icon, shortcut, variant = "ghost", size = "md", className, type = "button", ...rest }: IconButtonProps) {
  return (
    <Tooltip content={label} shortcut={shortcut}>
      <button type={type} aria-label={label} className={`icon-btn icon-btn-${size}${variant === "danger" ? " icon-btn-danger" : ""}${className ? ` ${className}` : ""}`} {...rest}>
        <span aria-hidden="true">{icon}</span>
      </button>
    </Tooltip>
  );
}
