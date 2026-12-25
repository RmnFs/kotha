import React from "react";
import { useTranslation } from "react-i18next";
import { useSettings } from "../../hooks/useSettings";
import { SettingContainer } from "../ui/SettingContainer";
import { Range } from "../ui/Slider";
import { Switch } from "../ui/ToggleSwitch";

/** Kotha's own sounds, with their volume in the same row. */
export const PlaySounds: React.FC = () => {
  const { t } = useTranslation();
  const { audioFeedbackEnabled, getSetting, updateSetting, isUpdating } =
    useSettings();

  return (
    <SettingContainer
      title={t("settings.sound.audioFeedback.label")}
      description={t("settings.sound.audioFeedback.description")}
    >
      <div className="flex items-center gap-6">
        {audioFeedbackEnabled && (
          <Range
            label={t("settings.sound.volume")}
            min={0}
            max={1}
            value={getSetting("audio_feedback_volume") ?? 0.5}
            onChange={(value) =>
              void updateSetting("audio_feedback_volume", value)
            }
          />
        )}
        <Switch
          label={t("settings.sound.audioFeedback.label")}
          checked={audioFeedbackEnabled}
          onChange={(enabled) => void updateSetting("audio_feedback", enabled)}
          disabled={isUpdating("audio_feedback")}
        />
      </div>
    </SettingContainer>
  );
};
