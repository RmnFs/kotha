import { useTranslation } from "react-i18next";
import { useSettings } from "@/hooks/useSettings";

/**
 * Where English runs and, when that is online, which service hears it. The
 * local model is in `modelStore`.
 */
export const useEnglish = () => {
  const { t } = useTranslation();
  const { settings } = useSettings();

  const provider = settings?.english_stt_provider_id ?? "openai";
  // One key per service, shared with Bangla. OpenAI's is stored with the
  // English letters keys.
  const key =
    (provider === "openai"
      ? settings?.bangla_romanization_api_keys
      : settings?.bangla_stt_api_keys)?.[provider] ?? "";

  return {
    online: settings?.english_engine === "online",
    provider,
    service: t(`bangla.provider.${provider}`, { defaultValue: provider }),
    key,
    keyMissing: !key.trim(),
  };
};
