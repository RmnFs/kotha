import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { commands } from "@/bindings";
import type { DoubleTapFn as DoubleTapFnValue } from "@/bindings";
import { Dropdown } from "../ui/Dropdown";
import { SettingContainer } from "../ui/SettingContainer";
import { useSettings } from "../../hooks/useSettings";

interface DoubleTapFnProps {
  descriptionMode?: "inline" | "tooltip";
  grouped?: boolean;
}

/** Chooses what tapping Fn two or three times records. Render on macOS only. */
export const DoubleTapFn: React.FC<DoubleTapFnProps> = React.memo(
  ({ descriptionMode = "tooltip", grouped = false }) => {
    const { t } = useTranslation();
    const { getSetting, refreshSettings } = useSettings();
    const [isSaving, setIsSaving] = useState(false);

    // The backend keeps the previous choice when the Fn listener cannot start,
    // so always reload the stored value and explain a failure.
    const save = async (action: DoubleTapFnValue) => {
      setIsSaving(true);
      try {
        const result = await commands.changeDoubleTapFnSetting(action);
        if (result.status === "error") {
          toast.error(t("settings.general.doubleTapFn.saveError"), {
            description: result.error,
          });
        }
        await refreshSettings();
      } finally {
        setIsSaving(false);
      }
    };

    const supported = getSetting("keyboard_implementation") === "handy_keys";
    const options: { value: DoubleTapFnValue; label: string }[] = [
      { value: "off", label: t("settings.general.doubleTapFn.options.off") },
      {
        value: "local",
        label: t("settings.general.doubleTapFn.options.local"),
      },
      {
        value: "bangla",
        label: t("settings.general.doubleTapFn.options.bangla"),
      },
      {
        value: "local_and_bangla",
        label: t("settings.general.doubleTapFn.options.localAndBangla"),
      },
    ];

    return (
      <SettingContainer
        title={t("settings.general.doubleTapFn.label")}
        description={
          supported
            ? t("settings.general.doubleTapFn.description")
            : t("settings.general.doubleTapFn.requiresHandyKeys")
        }
        descriptionMode={descriptionMode}
        grouped={grouped}
        layout="horizontal"
      >
        <Dropdown
          options={options}
          selectedValue={getSetting("double_tap_fn") ?? "off"}
          onSelect={(value) => void save(value as DoubleTapFnValue)}
          disabled={!supported || isSaving}
        />
      </SettingContainer>
    );
  },
);
