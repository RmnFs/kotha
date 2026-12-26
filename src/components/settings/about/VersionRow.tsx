import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { getVersion } from "@tauri-apps/api/app";
import { openUrl } from "@tauri-apps/plugin-opener";
import { commands, type UpdateState } from "@/bindings";
import { useUpdateStore } from "@/stores/updateStore";
import { Button } from "../../ui/Button";
import { SettingContainer } from "../../ui/SettingContainer";

/** The installed version, and everything about getting a newer one. */
export const VersionRow: React.FC = () => {
  const { t } = useTranslation();
  const update = useUpdateStore((state) => state.update);
  const [version, setVersion] = useState("");

  useEffect(() => {
    getVersion()
      .then(setVersion)
      .catch((error) => console.error("Failed to get app version:", error));
  }, []);

  return (
    <SettingContainer
      title={t("settings.about.version.title", { version })}
      description={
        update && (
          <span role="status">
            <UpdateStatus update={update} />
          </span>
        )
      }
    >
      {update && <UpdateControl update={update} />}
    </SettingContainer>
  );
};

const UpdateStatus: React.FC<{ update: UpdateState }> = ({ update }) => {
  const { t } = useTranslation();
  const { step, version, method, problem } = update;

  if (problem) {
    return (
      <span className={problem === "no_release" ? undefined : "text-error"}>
        {t(`settings.about.update.problems.${problem}`)}
      </span>
    );
  }
  if (step === "available") {
    return <>{t(`settings.about.update.available.${method}`, { version })}</>;
  }
  return <>{t(`settings.about.update.steps.${step}`, { version })}</>;
};

const UpdateControl: React.FC<{ update: UpdateState }> = ({ update }) => {
  const { t } = useTranslation();
  const { step, version, method, percentage, problem } = update;

  if (step === "downloading") {
    return (
      <div className="flex items-center gap-3">
        <div
          role="progressbar"
          aria-label={t("settings.about.update.steps.downloading", { version })}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={percentage ?? undefined}
          className="h-2 w-28 overflow-hidden rounded-full bg-control"
        >
          <div
            className="h-full rounded-full bg-background-ui"
            style={{ width: `${percentage ?? 0}%` }}
          />
        </div>
        {percentage !== null && (
          <span className="text-sm font-semibold tabular-nums">
            {t("settings.about.update.percentage", { percentage })}
          </span>
        )}
      </div>
    );
  }
  if (step === "waiting" || step === "installing") return null;

  // When Kotha cannot replace itself, the person still can.
  const byHand = method === "download" || problem === "install_failed";
  if (step === "available" && byHand) {
    return (
      <Button size="row" onClick={() => void openUrl(update.download_url)}>
        {t("settings.about.update.download")}
      </Button>
    );
  }
  if (step === "available" && method === "install") {
    return (
      <Button size="row" onClick={() => void commands.installUpdate()}>
        {t("settings.about.update.install")}
      </Button>
    );
  }
  return (
    <Button
      variant="secondary"
      size="row"
      disabled={step === "checking"}
      onClick={() => void commands.checkForUpdates()}
    >
      {t("settings.about.update.check")}
    </Button>
  );
};
