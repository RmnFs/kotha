import React from "react";
import { useTranslation } from "react-i18next";
import { useSettings } from "../../../hooks/useSettings";
import { SegmentedControl } from "../../ui/SegmentedControl";
import { SettingContainer } from "../../ui/SettingContainer";

/** Chooses English letters (Romanization) or Bangla script for typed Bangla. */
export const BanglaScript: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const value =
    (getSetting("bangla_romanization_enabled") ?? true) ? "letters" : "script";

  return (
    <SettingContainer
      title={t("settings.general.banglaScript.title")}
      description={t(`settings.general.banglaScript.example.${value}`)}
    >
      <SegmentedControl
        label={t("settings.general.banglaScript.title")}
        value={value}
        options={[
          {
            value: "letters",
            label: t("settings.general.banglaScript.options.letters"),
          },
          {
            value: "script",
            label: t("settings.general.banglaScript.options.script"),
          },
        ]}
        onChange={(next) =>
          void updateSetting("bangla_romanization_enabled", next === "letters")
        }
        disabled={isUpdating("bangla_romanization_enabled")}
      />
    </SettingContainer>
  );
};
