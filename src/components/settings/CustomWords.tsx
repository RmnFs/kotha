import React from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { useSettings } from "../../hooks/useSettings";
import { DraftInput } from "../ui/DraftInput";
import { SettingContainer } from "../ui/SettingContainer";

const MAX_WORD_LENGTH = 50;

const parseCustomWords = (text: string): string[] => {
  const words = text
    .split(",")
    .map((word) =>
      word
        .replace(/[<>"']/g, "")
        .replace(/\s+/g, " ")
        .trim(),
    )
    .filter(Boolean);
  return [...new Set(words)];
};

export const CustomWords: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const customWords = getSetting("custom_words") ?? [];

  const save = (text: string) => {
    const words = parseCustomWords(text);
    const tooLong = words.find((word) => word.length > MAX_WORD_LENGTH);
    if (tooLong) {
      toast.error(t("settings.advanced.customWords.tooLong"), {
        description: tooLong,
      });
    }
    return updateSetting(
      "custom_words",
      words.filter((word) => word.length <= MAX_WORD_LENGTH),
    );
  };

  return (
    <SettingContainer
      title={t("settings.advanced.customWords.title")}
      description={t("settings.advanced.customWords.description")}
    >
      <DraftInput
        value={customWords.join(", ")}
        onSave={save}
        placeholder={t("settings.advanced.customWords.placeholder")}
        disabled={isUpdating("custom_words")}
      />
    </SettingContainer>
  );
};
