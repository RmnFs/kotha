import React from "react";
import { useTranslation } from "react-i18next";
import type { ModelCardStatus } from "@/components/onboarding";
import { Button } from "../../ui/Button";
import { SettingContainer } from "../../ui/SettingContainer";

interface ModelRowProps {
  name: string;
  description: string;
  /** Paused is an unfinished download that can continue. */
  status: ModelCardStatus | "paused";
  percentage: number;
  /** MB/s, or 0 while unknown. */
  speed: number;
  /** The download lost its connection and is trying again. */
  waiting?: boolean;
  onUse: () => void;
  onDownload: () => void;
  onCancel: () => void;
  onDelete: () => void;
}

export const ModelRow: React.FC<ModelRowProps> = ({
  name,
  description,
  status,
  percentage,
  speed,
  waiting = false,
  onUse,
  onDownload,
  onCancel,
  onDelete,
}) => {
  const { t } = useTranslation();
  const label = (action: string) => `${action}: ${name}`;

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
          {waiting
            ? t("settings.models.english.waiting", { percentage: rounded })
            : speed > 0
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
  } else if (status === "paused") {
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
        <Button
          variant="secondary"
          size="row"
          aria-label={label(t("settings.models.english.continue"))}
          onClick={onDownload}
        >
          {t("settings.models.english.continue")}
        </Button>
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
