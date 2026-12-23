import React from "react";
import { useTranslation } from "react-i18next";
import { ShowOverlay } from "../ShowOverlay";
import { CustomWords } from "../CustomWords";
import { Disclosure } from "../../ui/Disclosure";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { SettingsPage } from "../../ui/SettingsPage";
import { StartHidden } from "../StartHidden";
import { AutostartToggle } from "../AutostartToggle";
import { ShowTrayIcon } from "../ShowTrayIcon";
import { PasteMethodSetting } from "../PasteMethod";
import { TypingToolSetting } from "../TypingTool";
import { ClipboardHandlingSetting } from "../ClipboardHandling";
import { AutoSubmit, AutoSubmitKeySelector } from "../AutoSubmit";
import { PostProcessingToggle } from "../PostProcessingToggle";
import { AppendTrailingSpace } from "../AppendTrailingSpace";
import { HistoryLimit } from "../HistoryLimit";
import { RecordingRetentionPeriodSelector } from "../RecordingRetentionPeriod";
import { ExperimentalToggle } from "../ExperimentalToggle";
import { useOsType } from "../../../hooks/useOsType";
import { useSettings } from "../../../hooks/useSettings";
import { KeyboardImplementationSelector } from "../debug/KeyboardImplementationSelector";
import { VoiceActivityDetection } from "../VoiceActivityDetection";
import { AccelerationSelector } from "../AccelerationSelector";
import { LazyStreamClose } from "../LazyStreamClose";

export const AdvancedSettings: React.FC = () => {
  const { t } = useTranslation();
  const osType = useOsType();
  const { getSetting } = useSettings();
  const experimentalEnabled = getSetting("experimental_enabled") || false;

  return (
    <SettingsPage title={t("sidebar.advanced")}>
      <SettingsGroup
        title={t("settings.advanced.groups.app", { context: osType })}
      >
        <AutostartToggle />
        <StartHidden />
        <ShowTrayIcon />
        <ShowOverlay />
      </SettingsGroup>

      <SettingsGroup title={t("settings.advanced.groups.typing")}>
        <AutoSubmit />
        <AppendTrailingSpace />
        <ClipboardHandlingSetting />
        <CustomWords />
      </SettingsGroup>

      <SettingsGroup title={t("settings.advanced.groups.history")}>
        <HistoryLimit />
        <RecordingRetentionPeriodSelector />
      </SettingsGroup>

      <Disclosure label={t("common.moreOptions")}>
        <PasteMethodSetting />
        <TypingToolSetting />
        <VoiceActivityDetection />
        <AutoSubmitKeySelector />
        <ExperimentalToggle />
        {experimentalEnabled && (
          <>
            <PostProcessingToggle />
            <KeyboardImplementationSelector />
            <AccelerationSelector />
            <LazyStreamClose />
          </>
        )}
      </Disclosure>
    </SettingsPage>
  );
};
