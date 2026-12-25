import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { ask } from "@tauri-apps/plugin-dialog";
import { toast } from "sonner";
import type { ModelInfo } from "@/bindings";
import type { ModelCardStatus } from "@/components/onboarding";
import { formatModelSize } from "@/lib/utils/format";
import {
  getTranslatedModelDescription,
  getTranslatedModelName,
} from "@/lib/utils/modelTranslation";
import { useModelStore } from "@/stores/modelStore";

export const isOnDisk = (model: ModelInfo) =>
  model.is_downloaded || model.is_custom;

/** The state of the English models, and what can be done with each of them. */
export const useEnglishModels = () => {
  const { t } = useTranslation();
  const store = useModelStore();
  const [switchingId, setSwitchingId] = useState<string | null>(null);
  const askingToDelete = useRef(false);

  const showStoreError = () => {
    const { error } = useModelStore.getState();
    if (error) toast.error(error);
  };

  const statusOf = (model: ModelInfo): ModelCardStatus => {
    if (model.id in store.extractingModels) return "extracting";
    if (model.id in store.verifyingModels) return "verifying";
    if (model.id in store.downloadingModels) return "downloading";
    if (!isOnDisk(model)) return "downloadable";
    if (model.id === switchingId) return "switching";
    return model.id === store.currentModel ? "active" : "available";
  };

  const use = async (modelId: string) => {
    setSwitchingId(modelId);
    try {
      if (!(await store.selectModel(modelId))) showStoreError();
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
          model.id === store.currentModel
            ? "settings.english.deleteActiveConfirm"
            : "settings.models.deleteConfirm",
          { modelName: getTranslatedModelName(model, t) },
        ),
        { title: t("settings.models.deleteTitle"), kind: "warning" },
      );
      if (confirmed && !(await store.deleteModel(model.id))) showStoreError();
    } catch (error) {
      toast.error(String(error));
    } finally {
      askingToDelete.current = false;
    }
  };

  /** Everything a `ModelRow` needs, except its texts. */
  const rowProps = (model: ModelInfo) => ({
    status: statusOf(model),
    percentage: store.downloadProgress[model.id]?.percentage ?? 0,
    speed: store.downloadStats[model.id]?.speed ?? 0,
    onUse: () => void use(model.id),
    onDownload: () => void store.downloadModel(model.id),
    onCancel: () => void store.cancelDownload(model.id),
    onDelete: () => void remove(model),
  });

  const describe = (model: ModelInfo) =>
    [
      getTranslatedModelDescription(model, t).replace(/[^.!?]$/, "$&."),
      model.supports_streaming && t("settings.english.list.live"),
      Number(model.size_mb) > 0 && `${formatModelSize(Number(model.size_mb))}.`,
    ]
      .filter(Boolean)
      .join(" ");

  return { models: store.models, switchingId, use, rowProps, describe };
};
