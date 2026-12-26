import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { commands, type ModelInfo } from "@/bindings";
import { useBangla } from "@/hooks/useBangla";
import { useDeviceName } from "@/hooks/useDeviceName";
import { useEnglish } from "@/hooks/useEnglish";
import { useSave } from "@/hooks/useSave";
import { formatModelSize } from "@/lib/utils/format";
import { useModelStore } from "@/stores/modelStore";
import { useEnglishStyles } from "../settings/english/useEnglishStyles";
import { SetupChoice, SetupPage } from "./SetupPage";

interface EnglishOnboardingProps {
  /** Setup is done; `page` is where something is still needed, if anywhere. */
  onComplete: (page: "home" | "bangla" | "english") => void;
}

/** Last question of setup. Nothing here has to finish before using Kotha. */
const EnglishOnboarding: React.FC<EnglishOnboardingProps> = ({
  onComplete,
}) => {
  const { t } = useTranslation();
  const save = useSave();
  const device = useDeviceName();
  const bangla = useBangla();
  const { serviceName } = useEnglish();
  const styles = useEnglishStyles();
  const { downloadModel, selectModel } = useModelStore();
  const [busy, setBusy] = useState(false);

  const choose = async (
    answer: () => Promise<boolean>,
    page: "home" | "english" = "home",
  ) => {
    setBusy(true);
    if (
      (await answer()) &&
      (await save(commands.finishOnboardingStep("english")))
    ) {
      // An online language needs its key first. Bangla comes first, and with
      // OpenAI the same key also covers English.
      onComplete(bangla.problem === "sttKeyMissing" ? "bangla" : page);
    } else {
      setBusy(false);
    }
  };

  const startOnDevice = async (model: ModelInfo) => {
    // A download goes on in the background, and English switches to it.
    const started = await (model.is_downloaded
      ? selectModel(model.id)
      : downloadModel(model.id));
    if (!started) {
      toast.error(t("errors.save"), {
        description: useModelStore.getState().error,
      });
    }
    return started;
  };

  return (
    <SetupPage
      title={t("onboarding.english.title")}
      description={t("onboarding.english.description")}
    >
      <section className="flex flex-col gap-3">
        <h2 className="text-base font-semibold">
          {t("onboarding.english.onDevice", { device })}
        </h2>
        {styles.map(({ style, model }) => (
          <SetupChoice
            key={style}
            title={t(`settings.english.styles.${style}.label`)}
            description={`${t(`settings.english.styles.${style}.text`)} ${
              model.is_downloaded
                ? t("onboarding.english.downloaded")
                : `${formatModelSize(Number(model.size_mb))}.`
            }`}
            badge={style === "quick" ? t("onboarding.recommended") : undefined}
            disabled={busy}
            onChoose={() => void choose(() => startOnDevice(model))}
          />
        ))}
      </section>
      <div className="flex gap-3">
        <SetupChoice
          className="flex-1"
          title={t("onboarding.english.online.title")}
          description={t("onboarding.english.online.description", {
            service: serviceName,
          })}
          disabled={busy}
          onChoose={() =>
            void choose(
              () => save(commands.changeEnglishEngineSetting("online")),
              "english",
            )
          }
        />
        <SetupChoice
          className="flex-1"
          title={t("onboarding.english.not_now.title")}
          description={t("onboarding.english.not_now.description")}
          disabled={busy}
          onChoose={() => void choose(async () => true)}
        />
      </div>
    </SetupPage>
  );
};

export default EnglishOnboarding;
