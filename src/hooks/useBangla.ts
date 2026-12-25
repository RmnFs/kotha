import { useTranslation } from "react-i18next";
import type { BanglaModelInfo } from "@/bindings";
import type { Place } from "@/hooks/usePlace";
import { useSettings } from "@/hooks/useSettings";
import { LETTER_SERVICES, type ServiceId } from "@/lib/constants/services";
import { useModelStore } from "@/stores/modelStore";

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

  const sttProvider = (settings?.bangla_stt_provider_id ??
    "openai") as ServiceId;
  // OpenAI has one key for both steps, stored with the English letters keys.
  const sttKey =
    (sttProvider === "openai"
      ? settings?.bangla_romanization_api_keys
      : settings?.bangla_stt_api_keys)?.[sttProvider] ?? "";

  // Flex can write English letters by itself, unless the user prefers a
  // service. Everything else needs one.
  const flexWritesLetters =
    localModel !== "sravaani" && !(settings?.bangla_letters_online ?? false);
  // An older version could save Groq, which no longer does this.
  const letterProvider =
    LETTER_SERVICES.find(
      (id) => id === (settings?.bangla_romanization_provider_id ?? "openai"),
    ) ?? null;
  const letterKey = letterProvider
    ? (settings?.bangla_romanization_api_keys?.[letterProvider] ?? "")
    : "";

  /** What Bangla needs to run in `place`, and what is missing there. */
  const planFor = (place: Place) => {
    const online = place === "online";
    const usesLetterService = letters && (online || !flexWritesLetters);
    const services = [
      online && sttProvider,
      usesLetterService && letterProvider,
    ].filter((id): id is ServiceId => Boolean(id));

    let problem: BanglaProblem | null = null;
    if (!online && !model?.is_downloaded)
      problem = downloading ? "downloading" : "missing";
    else if (online && !sttKey.trim()) problem = "sttKeyMissing";
    else if (usesLetterService && !letterProvider) problem = "chooseService";
    else if (usesLetterService && !letterKey.trim()) problem = "llmKeyMissing";

    return { usesLetterService, services: [...new Set(services)], problem };
  };

  const plan =
    engine === "not_set"
      ? {
          usesLetterService: false,
          services: [],
          problem: "notSetUp" as BanglaProblem,
        }
      : planFor(engine);

  return {
    ...plan,
    planFor,
    engine,
    onDevice,
    localModel,
    pendingModel,
    letters,
    flexWritesLetters,
    models,
    downloading,
    downloadPercentage: downloading ? Math.round(percentageOf(downloading)) : 0,
    percentageOf,
    sttProvider,
    sttKey,
    sttService: t(`common.services.${sttProvider}`, {
      defaultValue: sttProvider,
    }),
    letterProvider,
    letterService: letterProvider ? t(`common.services.${letterProvider}`) : "",
  };
};
