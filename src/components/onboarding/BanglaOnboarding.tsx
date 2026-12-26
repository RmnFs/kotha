import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import { useDeviceName } from "@/hooks/useDeviceName";
import { useSave } from "@/hooks/useSave";
import { formatBytes } from "@/lib/utils/format";
import { useModelStore } from "@/stores/modelStore";
import { SetupChoice, SetupPage } from "./SetupPage";

const CHOICES = ["on_device", "online", "not_now"] as const;
type Choice = (typeof CHOICES)[number];

interface BanglaOnboardingProps {
  onComplete: () => void;
}

/** First question of setup. Nothing here has to finish before using Kotha. */
const BanglaOnboarding: React.FC<BanglaOnboardingProps> = ({ onComplete }) => {
  const { t } = useTranslation();
  const save = useSave();
  const device = useDeviceName();
  const loadModels = useModelStore((state) => state.loadModels);
  const recommended = useModelStore((state) =>
    state.banglaModels.find((model) => model.model === "flex_small"),
  );
  const [busy, setBusy] = useState(false);

  const answer = async (choice: Choice) => {
    if (choice === "on_device") {
      // Returns at once; the download goes on in the background.
      return save(commands.downloadBanglaModel("flex_small"));
    }
    return choice === "online" ? save(commands.useBanglaOnline()) : true;
  };

  const choose = async (choice: Choice) => {
    setBusy(true);
    if (
      (await answer(choice)) &&
      (await save(commands.finishOnboardingStep("bangla")))
    ) {
      void loadModels();
      onComplete();
    } else {
      setBusy(false);
    }
  };

  return (
    <SetupPage
      title={t("onboarding.bangla.title")}
      description={t("onboarding.bangla.description")}
    >
      <div className="flex flex-col gap-3">
        {CHOICES.map((choice) => (
          <SetupChoice
            key={choice}
            title={t(`onboarding.bangla.${choice}.title`, { device })}
            description={t(`onboarding.bangla.${choice}.description`, {
              size: formatBytes(recommended?.size_bytes ?? 891_219_552),
            })}
            disabled={busy}
            onChoose={() => void choose(choice)}
          />
        ))}
      </div>
    </SetupPage>
  );
};

export default BanglaOnboarding;
