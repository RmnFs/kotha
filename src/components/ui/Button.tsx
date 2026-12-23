import React from "react";

interface ButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?:
    | "primary"
    | "primary-soft"
    | "secondary"
    | "warning"
    | "danger"
    | "danger-ghost"
    | "ghost";
  size?: "sm" | "md" | "lg" | "row";
}

export const Button: React.FC<ButtonProps> = ({
  children,
  className = "",
  variant = "primary",
  size = "md",
  ...props
}) => {
  const baseClasses =
    "font-semibold border focus:outline-none transition-[background-color,border-color,color,filter] disabled:opacity-50 disabled:cursor-not-allowed cursor-pointer";

  const variantClasses = {
    primary:
      "text-white bg-background-ui border-background-ui hover:brightness-110 focus-visible:ring-2 focus-visible:ring-logo-primary/40",
    "primary-soft":
      "text-text bg-control border-transparent hover:bg-logo-primary/25 focus-visible:ring-2 focus-visible:ring-logo-primary",
    secondary:
      "text-text bg-control border-transparent hover:bg-logo-primary/25 focus-visible:ring-2 focus-visible:ring-logo-primary",
    // For buttons on the pale yellow warning panel, which looks the same in
    // both themes (SecureInputWarning, FnKeyWarning).
    warning:
      "text-white bg-warning-ink border-warning-ink hover:bg-warning-ink/85 focus-visible:ring-2 focus-visible:ring-warning-ink/50",
    danger:
      "text-white bg-danger border-danger hover:brightness-110 focus-visible:ring-2 focus-visible:ring-error",
    "danger-ghost":
      "text-error border-transparent hover:bg-error/10 focus-visible:bg-error/15",
    ghost:
      "text-current border-transparent hover:bg-control focus-visible:bg-control",
  };

  const sizeClasses = {
    sm: "rounded-xl px-2 py-1 text-xs",
    md: "rounded-xl px-4 py-[5px] text-sm",
    lg: "rounded-xl px-4 py-2 text-base",
    // Matches the other controls in the row layout (see settingsRows.ts).
    row: "min-h-9 rounded-lg px-3.5 py-1 text-sm",
  };

  return (
    <button
      className={`${baseClasses} ${variantClasses[variant]} ${sizeClasses[size]} ${className}`}
      {...props}
    >
      {children}
    </button>
  );
};
