import { createContext, useContext } from "react";

/**
 * Two layouts share the setting components. Pages wrapped in `SettingsPage` use
 * plain rows with the help text always visible. Debug and Post Process are not
 * wrapped, so they keep the older boxed layout with tooltips.
 */
export const SettingsRowsContext = createContext(false);

export const useSettingsRows = () => useContext(SettingsRowsContext);

interface SettingRow {
  /** The row's title, used as the accessible name of its controls. */
  label: string;
  /** Full-width space under the row where a menu shows its options. */
  menuSlot: HTMLElement | null;
}

/** Set by `SettingContainer` in the row layout, and null in the boxed one. */
export const SettingRowContext = createContext<SettingRow | null>(null);

export const useSettingRow = () => useContext(SettingRowContext);
