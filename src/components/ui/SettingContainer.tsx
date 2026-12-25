import React, { useState } from "react";
import { SettingRowContext } from "./settingRow";

interface SettingContainerProps {
  title: string;
  description?: React.ReactNode;
  children?: React.ReactNode;
  /** Put the control under the text, over the full width. */
  stacked?: boolean;
  disabled?: boolean;
}

/** One row of a settings page: title and help, then the control. */
export const SettingContainer: React.FC<SettingContainerProps> = ({
  title,
  description,
  children,
  stacked = false,
  disabled = false,
}) => {
  const [menuSlot, setMenuSlot] = useState<HTMLElement | null>(null);

  return (
    <SettingRowContext.Provider value={{ label: title, menuSlot }}>
      <div className="flex flex-wrap items-center justify-between gap-x-5 gap-y-2 border-b border-border py-3">
        <div
          className={`min-w-0 flex-[1_1_13rem] ${disabled ? "opacity-50" : ""}`}
        >
          <p className="text-base font-semibold leading-5">{title}</p>
          {description && (
            <div className="text-sm leading-[1.35] text-mid-gray">
              {description}
            </div>
          )}
        </div>
        <div
          className={`relative min-w-0 max-w-full ${stacked ? "basis-full" : "flex items-center"}`}
        >
          {children}
        </div>
        <div ref={setMenuSlot} className="order-last basis-full empty:hidden" />
      </div>
    </SettingRowContext.Provider>
  );
};
