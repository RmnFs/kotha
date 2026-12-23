import React from "react";
import { useTranslation } from "react-i18next";
import { Dropdown } from "../ui/Dropdown";
import { SettingContainer } from "../ui/SettingContainer";
import { ToggleSwitch } from "../ui/ToggleSwitch";
import { useSettings } from "../../hooks/useSettings";
import { useOsType } from "../../hooks/useOsType";
import type { AutoSubmitKey } from "@/bindings";

const KEYS: AutoSubmitKey[] = ["enter", "cmd_enter", "ctrl_enter"];

/** Turns on pressing a key after the text is typed, to send a chat message. */
export const AutoSubmit: React.FC = () => {
  const { t } = useTranslation();
  const osType = useOsType();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const key = getSetting("auto_submit_key") ?? "enter";

  return (
    <ToggleSwitch
      checked={getSetting("auto_submit") ?? false}
      onChange={(enabled) => updateSetting("auto_submit", enabled)}
      isUpdating={isUpdating("auto_submit")}
      label={t("settings.advanced.autoSubmit.title")}
      description={t("settings.advanced.autoSubmit.description", {
        key: t(`settings.advanced.autoSubmit.keys.${key}`, { context: osType }),
      })}
    />
  );
};

/** Which key `AutoSubmit` presses. */
export const AutoSubmitKeySelector: React.FC = () => {
  const { t } = useTranslation();
  const osType = useOsType();
  const { getSetting, updateSetting, isUpdating } = useSettings();

  return (
    <SettingContainer
      title={t("settings.advanced.autoSubmit.key.title")}
      description={t("settings.advanced.autoSubmit.key.description")}
    >
      <Dropdown
        segmented
        options={KEYS.map((value) => ({
          value,
          label: t(`settings.advanced.autoSubmit.keys.${value}`, {
            context: osType,
          }),
        }))}
        selectedValue={getSetting("auto_submit_key") ?? "enter"}
        onSelect={(value) =>
          updateSetting("auto_submit_key", value as AutoSubmitKey)
        }
        disabled={isUpdating("auto_submit_key")}
      />
    </SettingContainer>
  );
};
