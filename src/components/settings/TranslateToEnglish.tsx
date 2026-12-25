import React from "react";
import { useTranslation } from "react-i18next";
import { ToggleSwitch } from "../ui/ToggleSwitch";
import { useSettings } from "../../hooks/useSettings";

export const TranslateToEnglish: React.FC = React.memo(() => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();

  const translateToEnglish = getSetting("translate_to_english") || false;

  return (
    <ToggleSwitch
      checked={translateToEnglish}
      onChange={(enabled) => updateSetting("translate_to_english", enabled)}
      isUpdating={isUpdating("translate_to_english")}
      label={t("settings.advanced.translateToEnglish.label")}
      description={t("settings.advanced.translateToEnglish.description")}
    />
  );
});
