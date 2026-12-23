import React from "react";
import { useTranslation } from "react-i18next";
import { useSettings } from "../../hooks/useSettings";
import { DraftInput } from "../ui/DraftInput";
import { SettingContainer } from "../ui/SettingContainer";

const MAX_ENTRIES = 1000;

export const HistoryLimit: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();

  return (
    <SettingContainer
      title={t("settings.debug.historyLimit.title")}
      description={t("settings.debug.historyLimit.description")}
    >
      {/* Saving deletes the entries over the limit at once, so a half-typed
          number must never be saved. */}
      <DraftInput
        type="number"
        min={0}
        max={MAX_ENTRIES}
        value={String(getSetting("history_limit") ?? 5)}
        onSave={(text) => {
          const limit = Number(text);
          if (text.trim() && Number.isInteger(limit) && limit >= 0) {
            return updateSetting("history_limit", Math.min(limit, MAX_ENTRIES));
          }
        }}
        disabled={isUpdating("history_limit")}
        className="w-24"
      />
    </SettingContainer>
  );
};
