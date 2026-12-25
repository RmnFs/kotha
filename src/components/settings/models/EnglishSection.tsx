import React, { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { ask } from "@tauri-apps/plugin-dialog";
import { toast } from "sonner";
import {
  commands,
  MAX_ENGLISH_MINUTES,
  type EnglishEngine,
  type ModelInfo,
} from "@/bindings";
import type { ModelCardStatus } from "@/components/onboarding";
import { useBangla } from "@/hooks/useBangla";
import { useEnglish } from "@/hooks/useEnglish";
import { supportsLanguageCode } from "@/lib/constants/languages";
import { formatModelSize } from "@/lib/utils/format";
import {
  getTranslatedModelDescription,
  getTranslatedModelName,
} from "@/lib/utils/modelTranslation";
import { useEnglishDownloadId, useModelStore } from "@/stores/modelStore";
import { Button } from "../../ui/Button";
import { Input } from "../../ui/Input";
import { SegmentedControl } from "../../ui/SegmentedControl";
import { SettingContainer } from "../../ui/SettingContainer";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { ModelUnloadTimeoutSetting } from "../ModelUnloadTimeout";
import { useSave } from "./BanglaServices";
import { EnglishService } from "./EnglishService";
import { ModelOptions } from "./ModelOptions";
import { ModelRow } from "./ModelRow";
import { ModelSection } from "./ModelSection";

// Older .bin/ONNX downloads that the catalog replaced. They keep working when
// already on disk, but are no longer offered.
const isLegacyModel = (model: ModelInfo): boolean =>
  typeof model.source === "object" && "Url" in model.source;

const PLACES = ["on_device", "online"] as const;

interface EnglishSectionProps {
  open: boolean;
  onToggle: () => void;
}

/**
 * Where English runs, and what that needs: a model on this device, or the key
 * of an online service.
 */
export const EnglishSection: React.FC<EnglishSectionProps> = ({
  open,
  onToggle,
}) => {
  const { t } = useTranslation();
  const save = useSave("english.errors.save");
  const { online, service, keyMissing } = useEnglish();
  const { onDevice: banglaOnDevice } = useBangla();
  const [showAll, setShowAll] = useState(false);
  const [query, setQuery] = useState("");
  const [switchingId, setSwitchingId] = useState<string | null>(null);
  const askingToDelete = useRef(false);
  const {
    models,
    currentModel,
    downloadingModels,
    downloadProgress,
    downloadStats,
    verifyingModels,
    extractingModels,
    isRescanning,
    downloadModel,
    cancelDownload,
    selectModel,
    deleteModel,
    rescanLocalModels,
  } = useModelStore();

  const activeModel = models.find((model) => model.id === currentModel);
  const isOnDisk = (model: ModelInfo) => model.is_downloaded || model.is_custom;
  const isBusy = (model: ModelInfo) =>
    model.id in downloadingModels ||
    model.id in verifyingModels ||
    model.id in extractingModels;

  const statusOf = (model: ModelInfo): ModelCardStatus => {
    if (model.id in extractingModels) return "extracting";
    if (model.id in verifyingModels) return "verifying";
    if (model.id in downloadingModels) return "downloading";
    if (!isOnDisk(model)) return "downloadable";
    if (model.id === switchingId) return "switching";
    return model.id === currentModel ? "active" : "available";
  };

  // Anything on disk always shows, whatever language it does, so nobody loses
  // a model they already have. The rest must do English.
  const search = showAll ? query.trim().toLowerCase() : "";
  const visibleModels = models
    .filter(
      (model) =>
        isOnDisk(model) ||
        isBusy(model) ||
        (!isLegacyModel(model) &&
          (showAll
            ? supportsLanguageCode(model.supported_languages, "en")
            : model.is_recommended)),
    )
    .filter((model) =>
      `${getTranslatedModelName(model, t)} ${getTranslatedModelDescription(model, t)}`
        .toLowerCase()
        .includes(search),
    )
    .sort(
      (a, b) =>
        Number(b.is_recommended) - Number(a.is_recommended) ||
        Number(a.is_custom) - Number(b.is_custom),
    );

  const describe = (model: ModelInfo) =>
    [
      getTranslatedModelDescription(model, t).replace(/[^.!?]$/, "$&."),
      model.supports_streaming && t("settings.models.english.live"),
      Number(model.size_mb) > 0 && `${formatModelSize(Number(model.size_mb))}.`,
    ]
      .filter(Boolean)
      .join(" ");

  const showStoreError = () => {
    const { error } = useModelStore.getState();
    if (error) toast.error(error);
  };

  const use = async (modelId: string) => {
    setSwitchingId(modelId);
    try {
      if (!(await selectModel(modelId))) showStoreError();
    } finally {
      setSwitchingId(null);
    }
  };

  const remove = async (model: ModelInfo) => {
    // A double click must not open the question twice.
    if (askingToDelete.current) return;
    askingToDelete.current = true;
    try {
      const confirmed = await ask(
        t(
          model.id === currentModel
            ? "settings.models.english.deleteActiveConfirm"
            : "settings.models.english.deleteConfirm",
          { modelName: getTranslatedModelName(model, t) },
        ),
        { title: t("settings.models.english.deleteTitle"), kind: "warning" },
      );
      if (confirmed && !(await deleteModel(model.id))) showStoreError();
    } catch (error) {
      toast.error(String(error));
    } finally {
      askingToDelete.current = false;
    }
  };

  const downloadingId = useEnglishDownloadId();
  const modelStatus = activeModel
    ? t("settings.models.ready")
    : downloadingId
      ? t("settings.models.english.downloading", {
          percentage: Math.round(
            downloadProgress[downloadingId]?.percentage ?? 0,
          ),
        })
      : t("settings.models.english.missing");
  const serviceStatus = keyMissing
    ? t("settings.models.keyMissing", { service })
    : t("settings.models.ready");
  const modelName = activeModel
    ? getTranslatedModelName(activeModel, t)
    : t("settings.models.english.noModel");
  const footerKey = !online ? "onDevice" : keyMissing ? "keyMissing" : "online";

  return (
    <ModelSection
      title={t("settings.general.languages.english")}
      using={online ? service : modelName}
      status={online ? serviceStatus : modelStatus}
      problem={online ? keyMissing : !activeModel && !downloadingId}
      footer={t(`settings.models.english.footer.${footerKey}`, {
        minutes: MAX_ENGLISH_MINUTES,
        service,
      })}
      open={open}
      onToggle={onToggle}
    >
      <div className="flex flex-col">
        <SettingContainer
          title={t("settings.models.english.engine.title")}
          description={t(
            `settings.models.english.engine.description.${online ? "online" : "on_device"}`,
          )}
        >
          <SegmentedControl
            label={t("settings.models.english.engine.title")}
            value={online ? "online" : "on_device"}
            options={PLACES.map((value) => ({
              value,
              label: t(`settings.models.english.engine.${value}`),
            }))}
            onChange={(next) =>
              void save(
                commands.changeEnglishEngineSetting(next as EnglishEngine),
              )
            }
          />
        </SettingContainer>
      </div>
      {online ? (
        <EnglishService />
      ) : (
        <>
          <SettingsGroup nested title={t("settings.models.english.model")}>
            {showAll && (
              <SettingContainer title={t("settings.models.english.find")}>
                <Input
                  value={query}
                  onChange={(event) => setQuery(event.target.value)}
                  placeholder={t("settings.models.english.findPlaceholder")}
                  aria-label={t("settings.models.english.find")}
                  className="min-h-9 w-60 max-w-full"
                />
              </SettingContainer>
            )}
            {visibleModels.map((model) => (
              <ModelRow
                key={model.id}
                name={getTranslatedModelName(model, t)}
                description={describe(model)}
                status={statusOf(model)}
                percentage={downloadProgress[model.id]?.percentage ?? 0}
                speed={downloadStats[model.id]?.speed ?? 0}
                onUse={() => void use(model.id)}
                onDownload={() => void downloadModel(model.id)}
                onCancel={() => void cancelDownload(model.id)}
                onDelete={() => void remove(model)}
              />
            ))}
            {visibleModels.length === 0 && (
              <p className="border-b border-border py-3 text-base text-mid-gray">
                {t("settings.models.english.noMatch")}
              </p>
            )}
            {showAll && (
              <SettingContainer
                title={t("settings.models.english.rescan.title")}
                description={t("settings.models.english.rescan.description")}
              >
                <Button
                  variant="secondary"
                  size="row"
                  disabled={isRescanning}
                  onClick={() => void rescanLocalModels()}
                >
                  {t("settings.models.english.rescan.button")}
                </Button>
              </SettingContainer>
            )}
            <SettingContainer
              title={t("settings.models.english.all.title")}
              description={t("settings.models.english.all.description")}
            >
              <Button
                variant="secondary"
                size="row"
                onClick={() => {
                  setShowAll(!showAll);
                  setQuery("");
                }}
              >
                {t(`settings.models.english.all.${showAll ? "hide" : "show"}`)}
              </Button>
            </SettingContainer>
          </SettingsGroup>
        </>
      )}
      {/* Also decides when the Bangla model is unloaded. */}
      {(!online || banglaOnDevice) && (
        <SettingsGroup nested title={t("settings.models.english.memory")}>
          <ModelUnloadTimeoutSetting />
        </SettingsGroup>
      )}
      {!online && activeModel && <ModelOptions model={activeModel} />}
    </ModelSection>
  );
};
