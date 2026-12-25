import React from "react";
import { useTranslation } from "react-i18next";
import { useSettings } from "../../hooks/useSettings";
import { Dropdown } from "../ui/Dropdown";
import { SettingContainer } from "../ui/SettingContainer";

/**
 * How long the microphone stays on after a recording. One choice for two saved
 * settings: "always" makes the 30 seconds pointless.
 */
export const MicrophoneBetweenRecordings: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const value = getSetting("always_on_microphone")
    ? "always"
    : getSetting("lazy_stream_close")
      ? "seconds30"
      : "off";

  const choose = async (next: string) => {
    await updateSetting("lazy_stream_close", next === "seconds30");
    if ((next === "always") !== (value === "always"))
      await updateSetting("always_on_microphone", next === "always");
  };

  return (
    <SettingContainer
      title={t("settings.sound.between.title")}
      description={t("settings.sound.between.description")}
    >
      <Dropdown
        options={["off", "seconds30", "always"].map((option) => ({
          value: option,
          label: t(`settings.sound.between.${option}`),
        }))}
        selectedValue={value}
        onSelect={(next) => void choose(next)}
        disabled={
          isUpdating("lazy_stream_close") || isUpdating("always_on_microphone")
        }
      />
    </SettingContainer>
  );
};
