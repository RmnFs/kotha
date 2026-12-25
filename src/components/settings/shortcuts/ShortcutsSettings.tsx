import React from "react";
import { useTranslation } from "react-i18next";
import { useOsType } from "@/hooks/useOsType";
import { useSettings } from "@/hooks/useSettings";
import { AdvancedSection } from "../../ui/AdvancedSection";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { SettingsPage } from "../../ui/SettingsPage";
import { DoubleTapFn } from "../DoubleTapFn";
import { FnKeyWarning } from "../FnKeyWarning";
import { PushToTalk } from "../PushToTalk";
import { ShortcutInput } from "../ShortcutInput";

export const ShortcutsSettings: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting } = useSettings();
  const osType = useOsType();
  const isMac = osType === "macos";
  const fnTapsOn =
    isMac &&
    getSetting("keyboard_implementation") === "handy_keys" &&
    (getSetting("double_tap_fn") ?? "off") !== "off";

  return (
    <SettingsPage title={t("sidebar.shortcuts")}>
      {fnTapsOn && <FnKeyWarning />}
      {isMac && (
        <SettingsGroup title={t("settings.shortcuts.fn.title")}>
          <DoubleTapFn />
        </SettingsGroup>
      )}
      <SettingsGroup title={t("settings.shortcuts.keys.title")}>
        <ShortcutInput shortcutId="transcribe_bangla_romanized" />
        <ShortcutInput shortcutId="transcribe" />
        <PushToTalk />
      </SettingsGroup>
      {/* Not on Linux: its dynamic shortcuts are unstable, so the backend
          never registers Cancel there. */}
      {osType !== "linux" && (
        <AdvancedSection>
          <SettingsGroup>
            <ShortcutInput shortcutId="cancel" />
          </SettingsGroup>
        </AdvancedSection>
      )}
    </SettingsPage>
  );
};
