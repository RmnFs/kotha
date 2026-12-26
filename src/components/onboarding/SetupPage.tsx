import React from "react";
import Badge from "../ui/Badge";
import KothaWordmark from "../icons/KothaWordmark";

interface SetupPageProps {
  title: string;
  description: string;
  children: React.ReactNode;
}

/** One question of the first-time setup. */
export const SetupPage: React.FC<SetupPageProps> = ({
  title,
  description,
  children,
}) => (
  <div className="flex h-screen w-screen flex-col gap-5 overflow-y-auto bg-background px-6 py-7 text-text">
    <div className="flex shrink-0 flex-col items-center">
      <KothaWordmark />
    </div>
    <div className="mx-auto my-auto flex w-full max-w-[600px] flex-col gap-5 pb-5">
      <div className="text-center">
        <h1 className="text-2xl font-bold leading-8">{title}</h1>
        <p className="text-base text-mid-gray">{description}</p>
      </div>
      {children}
    </div>
  </div>
);

interface SetupChoiceProps {
  title: string;
  description: string;
  badge?: string;
  disabled: boolean;
  onChoose: () => void;
  className?: string;
}

/** An answer. Choosing it goes straight to the next question. */
export const SetupChoice: React.FC<SetupChoiceProps> = ({
  title,
  description,
  badge,
  disabled,
  onChoose,
  className = "",
}) => (
  <button
    type="button"
    disabled={disabled}
    onClick={onChoose}
    className={`flex cursor-pointer flex-col items-start rounded-xl border border-border bg-panel px-4.5 py-3 text-start transition-colors hover:border-logo-primary focus-visible:outline-2 focus-visible:outline-logo-primary disabled:cursor-default disabled:opacity-60 ${className}`}
  >
    <span className="flex items-center gap-2.5 text-lg font-bold leading-6">
      {title}
      {badge && <Badge>{badge}</Badge>}
    </span>
    <span className="block text-sm leading-5 text-mid-gray">{description}</span>
  </button>
);
