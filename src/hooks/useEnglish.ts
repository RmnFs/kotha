import { useTranslation } from "react-i18next";
import { useSettings } from "@/hooks/useSettings";
import type { ServiceId } from "@/lib/constants/services";
import { useEnglishDownloadId, useModelStore } from "@/stores/modelStore";

/** What keeps English from working. */
export type EnglishProblem =
  | "notSetUp"
  | "downloading"
  | "missing"
  | "keyMissing";

/**
 * How the English shortcut works right now: where it runs, which model or
 * service hears it, and what is missing.
 */
export const useEnglish = () => {
  const { t } = useTranslation();
  const { settings } = useSettings();
  const { models, currentModel, loading, downloadProgress } = useModelStore();
  const downloadingId = useEnglishDownloadId();

  const online = settings?.english_engine === "online";
  const activeModel = models.find((model) => model.id === currentModel);
  const service = (settings?.english_stt_provider_id ?? "openai") as ServiceId;
  // One key per service, shared with Bangla. OpenAI's is stored with the
  // English letters keys.
  const key =
    (service === "openai"
      ? settings?.bangla_romanization_api_keys
      : settings?.bangla_stt_api_keys)?.[service] ?? "";
  const keyMissing = !key.trim();

  /** What is missing for English to run in one of the two places. */
  const problemFor = (inOnline: boolean): EnglishProblem | null => {
    if (inOnline) return keyMissing ? "keyMissing" : null;
    // Nothing is known until the list has loaded.
    if (activeModel || loading) return null;
    if (downloadingId) return "downloading";
    // Skipped in setup, or its model was deleted. A download that stopped
    // halfway is missing instead.
    const asked = currentModel || settings?.english_pending_model;
    return online || asked ? "missing" : "notSetUp";
  };

  return {
    online,
    problem: problemFor(online),
    problemFor,
    activeModel,
    downloadPercentage: Math.round(
      downloadingId ? (downloadProgress[downloadingId]?.percentage ?? 0) : 0,
    ),
    service,
    serviceName: t(`common.services.${service}`, { defaultValue: service }),
    keyMissing,
  };
};
