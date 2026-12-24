import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { commands } from "@/bindings";
import { useSettings } from "@/hooks/useSettings";
import { formatBytes } from "@/lib/utils/format";
import { useModelStore } from "@/stores/modelStore";
import KothaWordmark from "../icons/KothaWordmark";

const CHOICES = ["on_device", "online", "not_now"] as const;
export type BanglaChoice = (typeof CHOICES)[number];

interface BanglaOnboardingProps {
  onComplete: (choice: BanglaChoice) => void;
}

/** Optional last step of setup. Nothing here has to finish before using Kotha. */
const BanglaOnboarding: React.FC<BanglaOnboardingProps> = ({ onComplete }) => {
  const { t } = useTranslation();
  const { refreshSettings } = useSettings();
  const loadModels = useModelStore((state) => state.loadModels);
  const recommended = useModelStore((state) =>
    state.banglaModels.find((model) => model.model === "flex_small"),
  );
  const [busy, setBusy] = useState(false);

  const choose = async (choice: BanglaChoice) => {
    setBusy(true);
    try {
      if (choice === "on_device") {
        // Returns at once; the download goes on in the background.
        await commands.downloadBanglaModel("flex_small");
      } else if (choice === "online") {
        await commands.useBanglaOnline();
      }
      await Promise.all([refreshSettings(), loadModels()]);
      onComplete(choice);
    } catch (error) {
      toast.error(t("bangla.errors.save"), { description: String(error) });
      setBusy(false);
    }
  };

  return (
    <div className="h-screen w-screen flex flex-col px-6 py-7 gap-5 inset-0 bg-background text-text">
      <div className="flex flex-col items-center gap-3 shrink-0">
        <KothaWordmark />
      </div>
      <div className="mx-auto flex w-full max-w-[600px] flex-1 flex-col justify-center gap-5 pb-10">
        <div className="text-center">
          <h1 className="text-2xl font-bold leading-8">
            {t("onboarding.bangla.title")}
          </h1>
          <p className="text-base text-mid-gray">
            {t("onboarding.bangla.description")}
          </p>
        </div>
        <div className="flex flex-col gap-3">
          {CHOICES.map((choice) => (
            <button
              key={choice}
              type="button"
              disabled={busy}
              onClick={() => void choose(choice)}
              className="cursor-pointer rounded-xl border border-border bg-panel px-4.5 py-3.5 text-start transition-colors hover:border-logo-primary focus-visible:outline-2 focus-visible:outline-logo-primary disabled:cursor-default disabled:opacity-60"
            >
              <span className="block text-lg font-bold leading-6">
                {t(`onboarding.bangla.${choice}.title`)}
              </span>
              <span className="block text-sm leading-5 text-mid-gray">
                {t(`onboarding.bangla.${choice}.description`, {
                  size: formatBytes(recommended?.size_bytes ?? 891_219_552),
                })}
              </span>
            </button>
          ))}
        </div>
      </div>
    </div>
  );
};

export default BanglaOnboarding;
