import React from "react";

interface SettingsGroupProps {
  title?: string;
  children: React.ReactNode;
}

/** Rows that belong together, under one heading. */
export const SettingsGroup: React.FC<SettingsGroupProps> = ({
  title,
  children,
}) => (
  <section className="flex flex-col">
    {title && <h2 className="text-[19px] font-bold leading-6">{title}</h2>}
    {children}
  </section>
);
