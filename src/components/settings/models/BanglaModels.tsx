import React, { useRef } from "react";
import { useTranslation } from "react-i18next";
import { ask } from "@tauri-apps/plugin-dialog";
import { toast } from "sonner";
import { commands, type BanglaModelInfo } from "@/bindings";
import { useBangla } from "@/hooks/useBangla";
import { useSettings } from "@/hooks/useSettings";
import { formatBytes } from "@/lib/utils/format";
import { useModelStore } from "@/stores/modelStore";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { ModelRow } from "./ModelRow";

interface BanglaModelsProps {
  onShowCredits: () => void;
}

/** The Bangla models that run on this device: download, use and delete. */
export const BanglaModels: React.FC<BanglaModelsProps> = ({
  onShowCredits,
}) => {
  const { t } = useTranslation();
  const { refreshSettings } = useSettings();
  const { models, engine, localModel, letters, percentageOf } = useBangla();
  const { verifyingModels, reconnectingModels, downloadStats, loadModels } =
    useModelStore();
  const askingToDelete = useRef(false);

  const nameOf = (model: BanglaModelInfo) =>
    t(`settings.models.bangla.models.${model.model}.name`);
  const inUse = (model: BanglaModelInfo) =>
    engine === "on_device" && model.model === localModel && model.is_downloaded;

  const statusOf = (model: BanglaModelInfo) => {
    if (model.id in verifyingModels) return "verifying";
    if (model.is_downloading) return "downloading";
    if (inUse(model)) return "active";
    if (model.is_downloaded) return "available";
    return model.partial_bytes > 0 ? "paused" : "downloadable";
  };

  const describe = (model: BanglaModelInfo) => {
    const key = `settings.models.bangla.models.${model.model}`;
    return [
      t(`${key}.description`),
      model.model === "sravaani" && letters && t(`${key}.letters`),
      `${formatBytes(model.size_bytes)}.`,
      statusOf(model) === "paused" &&
        t("settings.models.bangla.models.partial", {
          percentage: Math.floor(percentageOf(model)),
        }),
    ]
      .filter(Boolean)
      .join(" ");
  };

  const run = async (
    operation: Promise<{ status: string; error?: string } | void>,
  ) => {
    try {
      const result = await operation;
      if (result?.status === "error") throw new Error(result.error);
    } catch (error) {
      toast.error(t("bangla.errors.save"), { description: String(error) });
    }
    await Promise.all([refreshSettings(), loadModels()]);
  };

  const remove = async (model: BanglaModelInfo) => {
    // A double click must not open the question twice.
    if (askingToDelete.current) return;
    askingToDelete.current = true;
    try {
      const confirmed = await ask(
        t(
          inUse(model)
            ? "settings.models.bangla.deleteActiveConfirm"
            : "settings.models.english.deleteConfirm",
          { modelName: nameOf(model) },
        ),
        { title: t("settings.models.english.deleteTitle"), kind: "warning" },
      );
      if (confirmed) await run(commands.deleteBanglaModel(model.model));
    } finally {
      askingToDelete.current = false;
    }
  };

  const noneReady = !models.some((model) => model.is_downloaded);

  return (
    <SettingsGroup nested title={t("settings.models.english.model")}>
      {noneReady && (
        <p className="text-sm text-mid-gray">
          {t(
            `settings.models.bangla.engine.${engine === "online" ? "onlineUntilReady" : "readyToUse"}`,
          )}
        </p>
      )}
      {models.map((model) => (
        <ModelRow
          key={model.id}
          name={nameOf(model)}
          description={describe(model)}
          status={statusOf(model)}
          percentage={percentageOf(model)}
          speed={downloadStats[model.id]?.speed ?? 0}
          waiting={model.id in reconnectingModels}
          onUse={() => void run(commands.useBanglaModel(model.model))}
          onDownload={() => void run(commands.downloadBanglaModel(model.model))}
          onCancel={() => void run(commands.cancelBanglaDownload(model.model))}
          onDelete={() => void remove(model)}
        />
      ))}
      <button
        type="button"
        onClick={onShowCredits}
        className="mt-2 cursor-pointer self-start text-sm text-mid-gray underline underline-offset-2 hover:text-text"
      >
        {t("settings.models.credits")}
      </button>
    </SettingsGroup>
  );
};
