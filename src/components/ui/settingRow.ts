import { createContext, useContext } from "react";

interface SettingRow {
  /** The row's title, used as the accessible name of its controls. */
  label: string;
  /** Full-width space under the row where a menu shows its options. */
  menuSlot: HTMLElement | null;
}

/** Set by `SettingContainer` for the controls inside it. */
export const SettingRowContext = createContext<SettingRow>({
  label: "",
  menuSlot: null,
});

export const useSettingRow = () => useContext(SettingRowContext);
