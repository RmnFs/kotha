import React from "react";
import { useTranslation } from "react-i18next";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { SettingsPage } from "../../ui/SettingsPage";
import { AccelerationSelector } from "../AccelerationSelector";
import { AiCleanUp } from "./AiCleanUp";
import { BanglaConnection } from "./BanglaConnection";
import { BanglaDiagnosticCard } from "./BanglaDiagnosticCard";
import { KeyboardDiagnostic } from "./KeyboardDiagnostic";
import { KeyboardImplementationSelector } from "./KeyboardImplementationSelector";
import { LiveLogViewer } from "./LiveLogViewer";
import { LogLevelSelector } from "./LogLevelSelector";
import { PasteDelay } from "./PasteDelay";
import { RecordingBuffer } from "./RecordingBuffer";
import { ReliablePasteToggle } from "./ReliablePaste";
import { WhatsNewPreview } from "./WhatsNewPreview";
import { WordCorrectionThreshold } from "./WordCorrectionThreshold";

/** Tests and technical settings. Hidden until turned on in About. */
export const DebugSettings: React.FC = () => {
  const { t } = useTranslation();

  return (
    <SettingsPage title={t("sidebar.debug")}>
      <SettingsGroup title={t("settings.debug.groups.problem")}>
        <BanglaDiagnosticCard />
        <KeyboardDiagnostic />
        <LogLevelSelector />
        <LiveLogViewer />
      </SettingsGroup>
      <BanglaConnection />
      <AiCleanUp />
      <SettingsGroup title={t("settings.debug.groups.recording")}>
        <PasteDelay settingKey="paste_delay_ms" name="pasteDelay" />
        <PasteDelay settingKey="paste_delay_after_ms" name="pasteDelayAfter" />
        <ReliablePasteToggle />
        <RecordingBuffer />
        <WordCorrectionThreshold />
      </SettingsGroup>
      <SettingsGroup title={t("settings.debug.groups.engine")}>
        <KeyboardImplementationSelector />
        <AccelerationSelector />
        <WhatsNewPreview />
      </SettingsGroup>
    </SettingsPage>
  );
};
