import React, { useRef } from "react";
import { useTranslation } from "react-i18next";
import { ask } from "@tauri-apps/plugin-dialog";
import { commands, type BanglaModelInfo } from "@/bindings";
import { useBangla } from "@/hooks/useBangla";
import { useSave } from "@/hooks/useSave";
import { formatBytes } from "@/lib/utils/format";
import { useModelStore } from "@/stores/modelStore";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { ModelRow } from "../models/ModelRow";

interface BanglaModelRowProps {
  model: BanglaModelInfo;
  /** Shown instead of the model's own name. */
  name?: string;
}

/** Download, use or delete one Bangla model on this device. */
export const BanglaModelRow: React.FC<BanglaModelRowProps> = ({
  model,
  name,
}) => {
  const { t } = useTranslation();
  const save = useSave();
  const { engine, localModel, letters, percentageOf } = useBangla();
  const { verifyingModels, reconnectingModels, downloadStats, loadModels } =
    useModelStore();
  const askingToDelete = useRef(false);

  const key = `settings.bangla.models.${model.model}`;
  const inUse =
    engine === "on_device" && model.model === localModel && model.is_downloaded;

  let status: React.ComponentProps<typeof ModelRow>["status"] = "downloadable";
  if (model.id in verifyingModels) status = "verifying";
  else if (model.is_downloading) status = "downloading";
  else if (inUse) status = "active";
  else if (model.is_downloaded) status = "available";
  else if (model.partial_bytes > 0) status = "paused";

  const description = [
    t(`${key}.description`, { size: formatBytes(model.size_bytes) }),
    model.model === "sravaani" && letters && t(`${key}.letters`),
    status === "paused" &&
      t("settings.models.partial", {
        percentage: Math.floor(percentageOf(model)),
      }),
  ]
    .filter(Boolean)
    .join(" ");

  const run = async (operation: Parameters<typeof save>[0]) => {
    await save(operation);
    await loadModels();
  };

  const remove = async () => {
    // A double click must not open the question twice.
    if (askingToDelete.current) return;
    askingToDelete.current = true;
    try {
      const confirmed = await ask(
        t(
          inUse
            ? "settings.bangla.deleteActiveConfirm"
            : "settings.models.deleteConfirm",
          { modelName: t(`${key}.name`) },
        ),
        { title: t("settings.models.deleteTitle"), kind: "warning" },
      );
      if (confirmed) await run(commands.deleteBanglaModel(model.model));
    } finally {
      askingToDelete.current = false;
    }
  };

  return (
    <ModelRow
      name={name ?? t(`${key}.name`)}
      description={description}
      status={status}
      percentage={percentageOf(model)}
      speed={downloadStats[model.id]?.speed ?? 0}
      waiting={model.id in reconnectingModels}
      onUse={() => void run(commands.useBanglaModel(model.model))}
      onDownload={() => void run(commands.downloadBanglaModel(model.model))}
      onCancel={() => void run(commands.cancelBanglaDownload(model.model))}
      onDelete={() => void remove()}
    />
  );
};

/** All Bangla models that run on this device. */
export const BanglaModels: React.FC<{ onShowCredits: () => void }> = ({
  onShowCredits,
}) => {
  const { t } = useTranslation();
  const { models } = useBangla();

  return (
    <SettingsGroup title={t("settings.bangla.models.title")}>
      {models.map((model) => (
        <BanglaModelRow key={model.id} model={model} />
      ))}
      <button
        type="button"
        onClick={onShowCredits}
        className="mt-2 cursor-pointer self-start text-sm text-mid-gray underline underline-offset-2 hover:text-text"
      >
        {t("settings.bangla.models.credits")}
      </button>
    </SettingsGroup>
  );
};
