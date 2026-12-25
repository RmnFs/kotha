import React from "react";
import { useTranslation } from "react-i18next";
import type { AutoSubmitKey } from "@/bindings";
import { useOsType } from "../../hooks/useOsType";
import { useSettings } from "../../hooks/useSettings";
import { Dropdown } from "../ui/Dropdown";
import { SegmentedControl } from "../ui/SegmentedControl";
import { SettingContainer } from "../ui/SettingContainer";

const KEYS: AutoSubmitKey[] = ["enter", "cmd_enter", "ctrl_enter"];

/**
 * What Kotha adds after the text. One choice for two saved settings. A store
 * from before can have both on; it keeps doing both until something else is
 * chosen here.
 */
export const AfterText: React.FC = () => {
  const { t } = useTranslation();
  const osType = useOsType();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const key = getSetting("auto_submit_key") ?? "enter";
  const value = getSetting("auto_submit")
    ? "send"
    : getSetting("append_trailing_space")
      ? "space"
      : "nothing";

  const choose = async (next: string) => {
    await updateSetting("append_trailing_space", next === "space");
    await updateSetting("auto_submit", next === "send");
  };

  return (
    <SettingContainer
      title={t("settings.general.afterText.title")}
      description={t("settings.general.afterText.description", {
        key: t(`settings.general.sendKey.keys.enter`, { context: osType }),
      })}
    >
      <SegmentedControl
        label={t("settings.general.afterText.title")}
        value={value}
        options={["nothing", "space", "send"].map((option) => ({
          value: option,
          label: t(`settings.general.afterText.${option}`, {
            key: t(`settings.general.sendKey.keys.${key}`, { context: osType }),
          }),
        }))}
        onChange={(next) => void choose(next)}
        disabled={
          isUpdating("auto_submit") || isUpdating("append_trailing_space")
        }
      />
    </SettingContainer>
  );
};

/** Which key `AfterText` presses. */
export const SendKey: React.FC = () => {
  const { t } = useTranslation();
  const osType = useOsType();
  const { getSetting, updateSetting, isUpdating } = useSettings();

  return (
    <SettingContainer
      title={t("settings.general.sendKey.title")}
      description={t("settings.general.sendKey.description")}
    >
      <Dropdown
        segmented
        options={KEYS.map((value) => ({
          value,
          label: t(`settings.general.sendKey.keys.${value}`, {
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
