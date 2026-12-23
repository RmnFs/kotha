import React from "react";
import { useTranslation } from "react-i18next";
import { ToggleSwitch } from "../ui/ToggleSwitch";
import { useSettings } from "../../hooks/useSettings";

/** Leaves the new text on the clipboard instead of restoring what was there. */
export const ClipboardHandlingSetting: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();

  return (
    <ToggleSwitch
      checked={getSetting("clipboard_handling") === "copy_to_clipboard"}
      onChange={(keep) =>
        updateSetting(
          "clipboard_handling",
          keep ? "copy_to_clipboard" : "dont_modify",
        )
      }
      isUpdating={isUpdating("clipboard_handling")}
      label={t("settings.advanced.clipboardHandling.title")}
      description={t("settings.advanced.clipboardHandling.description")}
    />
  );
};
