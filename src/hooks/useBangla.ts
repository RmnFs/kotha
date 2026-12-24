import { useTranslation } from "react-i18next";
import type { BanglaModelInfo } from "@/bindings";
import { useSettings } from "@/hooks/useSettings";
import { useModelStore } from "@/stores/modelStore";

/** Services that can write Bangla in English letters. */
export const LETTER_SERVICES = ["openai", "gemini"];

/** What keeps Bangla from working fully, most important first. */
export type BanglaProblem =
  | "notSetUp"
  | "downloading"
  | "missing"
  | "sttKeyMissing"
  | "chooseService"
  | "llmKeyMissing";

/**
 * How the Bangla shortcut works right now: where it runs, what it still needs,
 * and which services take part. The backend decides the same in
 * `bangla_route.rs`.
 */
export const useBangla = () => {
  const { t } = useTranslation();
  const { settings } = useSettings();
  const models = useModelStore((state) => state.banglaModels);
  const progress = useModelStore((state) => state.downloadProgress);

  const engine = settings?.bangla_engine ?? "not_set";
  const onDevice = engine === "on_device";
  const localModel = settings?.bangla_local_model ?? "flex_small";
  const pendingModel = settings?.bangla_pending_model ?? null;
  const letters = settings?.bangla_romanization_enabled ?? true;

  const find = (name: string | null) =>
    models.find((model) => model.model === name);
  const percentageOf = (model: BanglaModelInfo) =>
    progress[model.id]?.percentage ||
    (100 * model.partial_bytes) / model.size_bytes;

  const model = find(localModel);
  const downloading = [model, find(pendingModel)].find(
    (candidate) => candidate?.is_downloading,
  );

  const sttProvider = settings?.bangla_stt_provider_id ?? "openai";
  // OpenAI has one key for both steps, stored with the English letters keys.
  const sttKey =
    (sttProvider === "openai"
      ? settings?.bangla_romanization_api_keys
      : settings?.bangla_stt_api_keys)?.[sttProvider] ?? "";

  // Flex writes English letters by itself; everything else needs a service.
  const usesLetterService =
    letters && !(onDevice && localModel !== "sravaani") && engine !== "not_set";
  const savedLetterProvider =
    settings?.bangla_romanization_provider_id ?? "openai";
  // An older version could save Groq, which no longer does this.
  const letterProvider = LETTER_SERVICES.includes(savedLetterProvider)
    ? savedLetterProvider
    : null;
  const letterKey = letterProvider
    ? (settings?.bangla_romanization_api_keys?.[letterProvider] ?? "")
    : "";

  let problem: BanglaProblem | null = null;
  if (engine === "not_set") problem = "notSetUp";
  else if (onDevice && !model?.is_downloaded)
    problem = downloading ? "downloading" : "missing";
  else if (!onDevice && !sttKey.trim()) problem = "sttKeyMissing";
  else if (usesLetterService && !letterProvider) problem = "chooseService";
  else if (usesLetterService && !letterKey.trim()) problem = "llmKeyMissing";

  return {
    engine,
    onDevice,
    localModel,
    pendingModel,
    letters,
    models,
    downloading,
    downloadPercentage: downloading ? Math.round(percentageOf(downloading)) : 0,
    percentageOf,
    problem,
    usesLetterService,
    sttProvider,
    sttKey,
    sttService: t(`bangla.provider.${sttProvider}`, {
      defaultValue: sttProvider,
    }),
    letterProvider,
    letterKey,
    letterService: letterProvider
      ? t(`bangla.romanization.provider.${letterProvider}`)
      : "",
  };
};
