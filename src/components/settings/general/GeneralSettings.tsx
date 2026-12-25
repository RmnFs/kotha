import React from "react";
import { useTranslation } from "react-i18next";
import { useBangla } from "@/hooks/useBangla";
import { useDeviceName } from "@/hooks/useDeviceName";
import { useEnglish } from "@/hooks/useEnglish";
import { useSettings } from "@/hooks/useSettings";
import { AdvancedSection } from "../../ui/AdvancedSection";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { SettingsPage } from "../../ui/SettingsPage";
import { AfterText, SendKey } from "../AfterText";
import { AutostartToggle } from "../AutostartToggle";
import { ChannelSelector } from "../ChannelSelector";
import { ClamshellMicrophoneSelector } from "../ClamshellMicrophoneSelector";
import { ClipboardHandlingSetting } from "../ClipboardHandling";
import { MicrophoneBetweenRecordings } from "../MicrophoneBetweenRecordings";
import { MicrophoneSelector } from "../MicrophoneSelector";
import { ModelUnloadTimeoutSetting } from "../ModelUnloadTimeout";
import { MuteWhileRecording } from "../MuteWhileRecording";
import { OutputDeviceSelector } from "../OutputDeviceSelector";
import { PasteMethodSetting } from "../PasteMethod";
import { PlaySounds } from "../PlaySounds";
import { RecordingBar, RecordingBarPosition } from "../RecordingBar";
import { ShowTrayIcon } from "../ShowTrayIcon";
import { SoundPicker } from "../SoundPicker";
import { StartHidden } from "../StartHidden";
import { ThemeSelector } from "../ThemeSelector";
import { TypingToolSetting } from "../TypingTool";
import { VoiceActivityDetection } from "../VoiceActivityDetection";

export const GeneralSettings: React.FC = () => {
  const { t } = useTranslation();
  const device = useDeviceName();
  const { audioFeedbackEnabled } = useSettings();
  const { onDevice: banglaOnDevice } = useBangla();
  const { online: englishOnline } = useEnglish();

  return (
    <SettingsPage title={t("sidebar.general")}>
      <SettingsGroup title={t("settings.sound.title")}>
        <MicrophoneSelector />
        <ChannelSelector />
        <MuteWhileRecording />
        <PlaySounds />
      </SettingsGroup>
      <SettingsGroup title={t("settings.general.groups.typing")}>
        <AfterText />
      </SettingsGroup>
      <SettingsGroup title={t("settings.general.groups.app", { device })}>
        <RecordingBar />
        <ThemeSelector />
        <AutostartToggle />
        <ShowTrayIcon />
      </SettingsGroup>

      <AdvancedSection>
        <SettingsGroup title={t("settings.general.groups.sound")}>
          <ClamshellMicrophoneSelector />
          <MicrophoneBetweenRecordings />
          <VoiceActivityDetection />
          {audioFeedbackEnabled && (
            <>
              <OutputDeviceSelector />
              <SoundPicker />
            </>
          )}
        </SettingsGroup>
        <SettingsGroup title={t("settings.general.groups.text")}>
          <PasteMethodSetting />
          <TypingToolSetting />
          <SendKey />
          <ClipboardHandlingSetting />
        </SettingsGroup>
        <SettingsGroup title={t("settings.general.groups.window")}>
          <RecordingBarPosition />
          <StartHidden />
          {/* Only models on this device use memory. */}
          {(!englishOnline || banglaOnDevice) && <ModelUnloadTimeoutSetting />}
        </SettingsGroup>
      </AdvancedSection>
    </SettingsPage>
  );
};
