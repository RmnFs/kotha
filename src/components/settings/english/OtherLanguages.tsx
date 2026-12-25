import React from "react";
import { useTranslation } from "react-i18next";
import type { ModelInfo } from "@/bindings";
import {
  CHINESE_LANGUAGE_CODE,
  getUniqueCapabilityLanguages,
} from "@/lib/constants/languages";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { LanguageSelector } from "../LanguageSelector";
import { TranslateToEnglish } from "../TranslateToEnglish";

/** Speech language and translation, for models that support them. */
export const OtherLanguages: React.FC<{ model: ModelInfo }> = ({ model }) => {
  const { t } = useTranslation();

  // A Chinese-only model cannot switch language, but it can still write
  // Simplified or Traditional characters.
  const languages = getUniqueCapabilityLanguages(model.supported_languages);
  const chineseOnly =
    languages.length === 1 && languages[0] === CHINESE_LANGUAGE_CODE;
  const showLanguage = model.supports_language_selection || chineseOnly;
  if (!showLanguage && !model.supports_translation) return null;

  return (
    <SettingsGroup title={t("settings.english.languages")}>
      {showLanguage && (
        <LanguageSelector
          supportedLanguages={model.supported_languages}
          supportsLanguageDetection={model.supports_language_detection}
        />
      )}
      {model.supports_translation && <TranslateToEnglish />}
    </SettingsGroup>
  );
};
