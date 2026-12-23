import React from "react";
import { SettingsRowsContext } from "./settingsRows";

interface SettingsPageProps {
  title: string;
  children: React.ReactNode;
}

/** A settings page in the row layout. See `settingsRows.ts`. */
export const SettingsPage: React.FC<SettingsPageProps> = ({
  title,
  children,
}) => (
  <SettingsRowsContext.Provider value={true}>
    <div className="mx-auto flex w-full max-w-3xl flex-col gap-6">
      <h1 className="text-[27px] font-bold leading-8 tracking-[-0.01em]">
        {title}
      </h1>
      {children}
    </div>
  </SettingsRowsContext.Provider>
);
