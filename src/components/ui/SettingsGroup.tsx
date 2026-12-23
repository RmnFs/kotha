import React from "react";
import { useSettingsRows } from "./settingsRows";

interface SettingsGroupProps {
  title?: string;
  description?: string;
  /** The group sits inside a section that already has an h2. */
  nested?: boolean;
  children: React.ReactNode;
}

export const SettingsGroup: React.FC<SettingsGroupProps> = ({
  title,
  description,
  nested = false,
  children,
}) => {
  const rows = useSettingsRows();
  const Heading = nested ? "h3" : "h2";
  if (rows) {
    return (
      <section className="flex flex-col">
        {title && (
          <Heading className="text-[19px] font-bold leading-6">{title}</Heading>
        )}
        {description && <p className="text-sm text-mid-gray">{description}</p>}
        {children}
      </section>
    );
  }

  return (
    <section className="space-y-2.5">
      {title && (
        <div className="px-1">
          <h2 className="text-xs font-semibold text-mid-gray uppercase tracking-[0.08em]">
            {title}
          </h2>
          {description && (
            <p className="text-xs text-mid-gray mt-1">{description}</p>
          )}
        </div>
      )}
      <div className="bg-surface border border-border rounded-2xl overflow-visible">
        <div className="divide-y divide-border/80">{children}</div>
      </div>
    </section>
  );
};
