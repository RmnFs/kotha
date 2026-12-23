import React from "react";
import { useTranslation } from "react-i18next";
import type { ModelInfo } from "@/bindings";
import type { ModelCardStatus } from "@/components/onboarding";
import { formatModelSize } from "@/lib/utils/format";
import {
  getTranslatedModelDescription,
  getTranslatedModelName,
} from "@/lib/utils/modelTranslation";
import { Button } from "../../ui/Button";
import { SettingContainer } from "../../ui/SettingContainer";

interface ModelRowProps {
  model: ModelInfo;
  status: ModelCardStatus;
  percentage: number;
  /** MB/s, or 0 while unknown. */
  speed: number;
  onUse: () => void;
  onDownload: () => void;
  onCancel: () => void;
  onDelete: () => void;
}

export const ModelRow: React.FC<ModelRowProps> = ({
  model,
  status,
  percentage,
  speed,
  onUse,
  onDownload,
  onCancel,
  onDelete,
}) => {
  const { t } = useTranslation();
  const name = getTranslatedModelName(model, t);
  const label = (action: string) => `${action}: ${name}`;

  const description = [
    getTranslatedModelDescription(model, t).replace(/[^.!?]$/, "$&."),
    model.supports_streaming && t("settings.models.english.live"),
    Number(model.size_mb) > 0 && `${formatModelSize(Number(model.size_mb))}.`,
  ]
    .filter(Boolean)
    .join(" ");

  let controls: React.ReactNode;
  if (status === "downloading") {
    const rounded = Math.round(percentage);
    controls = (
      <div className="flex items-center gap-3">
        <div
          role="progressbar"
          aria-label={name}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={rounded}
          className="h-2 w-28 overflow-hidden rounded-full bg-control"
        >
          <div
            className="h-full rounded-full bg-background-ui"
            style={{ width: `${percentage}%` }}
          />
        </div>
        <span className="text-sm font-semibold tabular-nums">
          {speed > 0
            ? t("settings.models.english.progress", {
                percentage: rounded,
                speed: speed.toFixed(1),
              })
            : `${rounded}%`}
        </span>
        <Button
          variant="secondary"
          size="row"
          aria-label={label(t("settings.models.english.cancel"))}
          onClick={onCancel}
        >
          {t("settings.models.english.cancel")}
        </Button>
      </div>
    );
  } else if (status === "available" || status === "active") {
    controls = (
      <div className="flex flex-wrap items-center gap-1.5">
        <Button
          variant="ghost"
          size="row"
          aria-label={label(t("common.delete"))}
          onClick={onDelete}
        >
          {t("common.delete")}
        </Button>
        {status === "active" ? (
          <span
            role="status"
            className="min-w-22 text-center text-base font-semibold"
          >
            {t("settings.models.english.inUse")}
          </span>
        ) : (
          <Button
            variant="secondary"
            size="row"
            className="min-w-22"
            aria-label={label(t("settings.models.english.use"))}
            onClick={onUse}
          >
            {t("settings.models.english.use")}
          </Button>
        )}
      </div>
    );
  } else if (status === "downloadable") {
    controls = (
      <Button
        variant="secondary"
        size="row"
        aria-label={label(t("settings.models.english.download"))}
        onClick={onDownload}
      >
        {t("settings.models.english.download")}
      </Button>
    );
  } else {
    const key = {
      switching: "starting",
      verifying: "verifying",
      extracting: "extracting",
    }[status];
    controls = (
      <span role="status" className="text-base font-semibold">
        {t(`settings.models.english.${key}`)}
      </span>
    );
  }

  return (
    <SettingContainer title={name} description={description}>
      {controls}
    </SettingContainer>
  );
};
