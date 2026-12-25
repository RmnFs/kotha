import React from "react";
import { useTranslation } from "react-i18next";
import { Slider } from "../../ui/Slider";
import { useSettings } from "../../../hooks/useSettings";

interface PasteDelayProps {
  settingKey: "paste_delay_ms" | "paste_delay_after_ms";
  /** Its texts, under `settings.debug`. */
  name: "pasteDelay" | "pasteDelayAfter";
}

export const PasteDelay: React.FC<PasteDelayProps> = ({ settingKey, name }) => {
  const { t } = useTranslation();
  const { settings, updateSetting, resetSetting, isUpdating } = useSettings();

  return (
    <Slider
      value={settings?.[settingKey] ?? 60}
      onChange={(value) => void updateSetting(settingKey, value)}
      onReset={() => void resetSetting(settingKey)}
      isResetting={isUpdating(settingKey)}
      min={10}
      max={500}
      step={10}
      label={t(`settings.debug.${name}.title`)}
      description={t(`settings.debug.${name}.description`)}
      formatValue={(v) => `${v} ms`}
    />
  );
};
