import React from "react";
import { useTranslation } from "react-i18next";
import { MicrophoneSelector } from "../MicrophoneSelector";
import { ChannelSelector } from "../ChannelSelector";
import { ShortcutInput } from "../ShortcutInput";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { SettingsPage } from "../../ui/SettingsPage";
import { OutputDeviceSelector } from "../OutputDeviceSelector";
import { PushToTalk } from "../PushToTalk";
import { DoubleTapFn } from "../DoubleTapFn";
import { FnKeyWarning } from "../FnKeyWarning";
import { AudioFeedback } from "../AudioFeedback";
import { useOsType } from "../../../hooks/useOsType";
import { useSettings } from "../../../hooks/useSettings";
import { VolumeSlider } from "../VolumeSlider";
import { MuteWhileRecording } from "../MuteWhileRecording";
import { ThemeSelector } from "../ThemeSelector";
import { BanglaScript } from "./BanglaScript";
import { RouteCards } from "./RouteCards";

export const GeneralSettings: React.FC = () => {
  const { t } = useTranslation();
  const { audioFeedbackEnabled, getSetting } = useSettings();
  const osType = useOsType();
  const isMac = osType === "macos";
  const doubleTapEnabled =
    isMac &&
    getSetting("keyboard_implementation") === "handy_keys" &&
    (getSetting("double_tap_fn") ?? "off") !== "off";

  return (
    <SettingsPage title={t("settings.general.title")}>
      <RouteCards />
      {doubleTapEnabled && <FnKeyWarning />}
      <SettingsGroup title={t("settings.general.groups.shortcuts")}>
        {isMac && <DoubleTapFn />}
        <ShortcutInput shortcutId="transcribe_bangla_romanized" />
        <ShortcutInput shortcutId="transcribe" />
        <PushToTalk />
        {/* Not on Linux: its dynamic shortcuts are unstable, so the backend
            never registers Cancel there. */}
        {osType !== "linux" && <ShortcutInput shortcutId="cancel" />}
      </SettingsGroup>
      <SettingsGroup title={t("settings.general.groups.bangla")}>
        <BanglaScript />
      </SettingsGroup>
      <SettingsGroup title={t("settings.sound.title")}>
        <MicrophoneSelector />
        <ChannelSelector />
        <MuteWhileRecording />
        <AudioFeedback />
        {audioFeedbackEnabled && (
          <>
            <VolumeSlider />
            <OutputDeviceSelector />
          </>
        )}
      </SettingsGroup>
      <SettingsGroup title={t("settings.general.groups.appearance")}>
        <ThemeSelector />
      </SettingsGroup>
    </SettingsPage>
  );
};
