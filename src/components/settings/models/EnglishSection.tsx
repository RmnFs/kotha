import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import type { ModelInfo } from "@/bindings";
import type { ModelCardStatus } from "@/components/onboarding";
import { useOsType } from "@/hooks/useOsType";
import { supportsLanguageCode } from "@/lib/constants/languages";
import {
  getTranslatedModelDescription,
  getTranslatedModelName,
} from "@/lib/utils/modelTranslation";
import { useModelStore } from "@/stores/modelStore";
import { Button } from "../../ui/Button";
import { Input } from "../../ui/Input";
import { SettingContainer } from "../../ui/SettingContainer";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { ModelUnloadTimeoutSetting } from "../ModelUnloadTimeout";
import { ModelOptions } from "./ModelOptions";
import { ModelRow } from "./ModelRow";
import { ModelSection } from "./ModelSection";

// Older .bin/ONNX downloads that the catalog replaced. They keep working when
// already on disk, but are no longer offered.
const isLegacyModel = (model: ModelInfo): boolean =>
  typeof model.source === "object" && "Url" in model.source;

interface EnglishSectionProps {
  open: boolean;
  onToggle: () => void;
}

export const EnglishSection: React.FC<EnglishSectionProps> = ({
  open,
  onToggle,
}) => {
  const { t } = useTranslation();
  const osType = useOsType();
  const [showAll, setShowAll] = useState(false);
  const [query, setQuery] = useState("");
  const [switchingId, setSwitchingId] = useState<string | null>(null);
  const [confirmingDeleteId, setConfirmingDeleteId] = useState<string | null>(
    null,
  );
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

  const showStoreError = () => {
    const { error } = useModelStore.getState();
    if (error) toast.error(error);
  };

  const use = async (modelId: string) => {
    setConfirmingDeleteId(null);
    setSwitchingId(modelId);
    try {
      if (!(await selectModel(modelId))) showStoreError();
    } finally {
      setSwitchingId(null);
    }
  };

  const remove = async (modelId: string) => {
    if (confirmingDeleteId !== modelId) {
      setConfirmingDeleteId(modelId);
      return;
    }
    setConfirmingDeleteId(null);
    if (!(await deleteModel(modelId))) showStoreError();
  };

  const downloadingId = Object.keys(downloadingModels)[0];
  const status = activeModel
    ? t("settings.models.ready")
    : downloadingId
      ? t("settings.models.english.downloading", {
          percentage: Math.round(
            downloadProgress[downloadingId]?.percentage ?? 0,
          ),
        })
      : t("settings.models.english.missing");

  return (
    <ModelSection
      title={t("settings.general.languages.english")}
      using={
        activeModel
          ? getTranslatedModelName(activeModel, t)
          : t("settings.models.english.noModel")
      }
      status={status}
      problem={!activeModel && !downloadingId}
      footer={t("settings.models.english.footer", { context: osType })}
      open={open}
      onToggle={onToggle}
    >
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
            model={model}
            status={statusOf(model)}
            percentage={downloadProgress[model.id]?.percentage ?? 0}
            speed={downloadStats[model.id]?.speed ?? 0}
            confirmingDelete={confirmingDeleteId === model.id}
            onUse={() => void use(model.id)}
            onDownload={() => void downloadModel(model.id)}
            onCancel={() => void cancelDownload(model.id)}
            onDelete={() => void remove(model.id)}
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
      <SettingsGroup nested title={t("settings.models.english.memory")}>
        <ModelUnloadTimeoutSetting />
      </SettingsGroup>
      {activeModel && <ModelOptions model={activeModel} />}
    </ModelSection>
  );
};
