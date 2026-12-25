import React from "react";
import { useTranslation } from "react-i18next";
import { SegmentedControl } from "../ui/SegmentedControl";
import { SettingContainer } from "../ui/SettingContainer";
import { useSettings } from "../../hooks/useSettings";

/** Whether the keyboard shortcuts are held down, or pressed twice. */
export const PushToTalk: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();

  return (
    <SettingContainer title={t("settings.shortcuts.mode.title")}>
      <SegmentedControl
        label={t("settings.shortcuts.mode.title")}
        value={getSetting("push_to_talk") ? "hold" : "press"}
        options={["hold", "press"].map((value) => ({
          value,
          label: t(`settings.shortcuts.mode.${value}`),
        }))}
        onChange={(next) => void updateSetting("push_to_talk", next === "hold")}
        disabled={isUpdating("push_to_talk")}
      />
    </SettingContainer>
  );
};
