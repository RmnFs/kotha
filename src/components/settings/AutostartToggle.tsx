import React from "react";
import { useTranslation } from "react-i18next";
import { ToggleSwitch } from "../ui/ToggleSwitch";
import { useSettings } from "../../hooks/useSettings";
import { useOsType } from "../../hooks/useOsType";

export const AutostartToggle: React.FC = React.memo(() => {
  const { t } = useTranslation();
  const osType = useOsType();
  const { getSetting, updateSetting, isUpdating } = useSettings();

  const autostartEnabled = getSetting("autostart_enabled") ?? false;

  return (
    <ToggleSwitch
      checked={autostartEnabled}
      onChange={(enabled) => updateSetting("autostart_enabled", enabled)}
      isUpdating={isUpdating("autostart_enabled")}
      label={t("settings.advanced.autostart.label")}
      description={t("settings.advanced.autostart.description", {
        context: osType,
      })}
    />
  );
});
