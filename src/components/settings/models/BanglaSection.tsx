import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { commands } from "@/bindings";
import { useBangla } from "@/hooks/useBangla";
import { useSettings } from "@/hooks/useSettings";
import { SegmentedControl } from "../../ui/SegmentedControl";
import { SettingContainer } from "../../ui/SettingContainer";
import { SettingsRowsContext } from "../../ui/settingsRows";
import { BanglaDiagnosticCard } from "../bangla/BanglaDiagnosticCard";
import { BanglaModels } from "./BanglaModels";
import {
  ConnectionDetails,
  HearingService,
  LetterService,
} from "./BanglaServices";
import { ModelSection } from "./ModelSection";

type Place = "on_device" | "online";

interface BanglaSectionProps {
  open: boolean;
  onToggle: () => void;
  onShowCredits: () => void;
}

/**
 * Where Bangla runs, and what that needs: a model on this device, or keys for
 * online services. Looking at On this device does not switch to it until a
 * model is there, so Online keeps working during the download.
 */
export const BanglaSection: React.FC<BanglaSectionProps> = ({
  open,
  onToggle,
  onShowCredits,
}) => {
  const { t } = useTranslation();
  const { settings, refreshSettings } = useSettings();
  const bangla = useBangla();
  const { engine, onDevice, letterService, problem, sttService } = bangla;
  const [chosenPlace, setChosenPlace] = useState<Place | null>(null);
  const place: Place | null =
    chosenPlace ??
    (bangla.pendingModel ? "on_device" : engine === "not_set" ? null : engine);

  const choose = async (next: Place) => {
    setChosenPlace(next);
    try {
      if (next === "online") {
        await commands.useBanglaOnline();
      } else {
        const ready = bangla.models.filter((model) => model.is_downloaded);
        const model =
          ready.find(({ model }) => model === bangla.localModel) ?? ready[0];
        if (!model) return;
        const result = await commands.useBanglaModel(model.model);
        if (result.status === "error") throw new Error(result.error);
      }
    } catch (error) {
      toast.error(t("bangla.errors.save"), { description: String(error) });
    }
    await refreshSettings();
  };

  const modelName = t(
    `settings.models.bangla.models.${bangla.localModel}.name`,
  );
  const first = onDevice ? modelName : sttService;
  const using =
    engine === "not_set"
      ? t("settings.models.bangla.status.notSetUp")
      : letterService &&
          bangla.usesLetterService &&
          !(engine === "online" && letterService === sttService)
        ? t("settings.models.bangla.using", { first, second: letterService })
        : first;

  const status = {
    notSetUp: "",
    downloading: t("settings.models.bangla.status.downloading", {
      percentage: bangla.downloadPercentage,
    }),
    missing: t("settings.models.bangla.status.missing"),
    sttKeyMissing: t("settings.models.keyMissing", { service: sttService }),
    chooseService: t("settings.models.chooseService"),
    llmKeyMissing: t("settings.models.keyMissing", { service: letterService }),
    ready: t("settings.models.ready"),
  }[problem ?? "ready"];

  const footerKey =
    problem === "downloading"
      ? "missing"
      : (problem ??
        (!onDevice
          ? "ready"
          : bangla.usesLetterService
            ? "onDeviceThenService"
            : "onDevice"));

  return (
    <ModelSection
      title="বাংলা"
      using={using}
      status={status}
      problem={
        problem !== null && problem !== "downloading" && problem !== "notSetUp"
      }
      footer={t(`settings.models.bangla.footer.${footerKey}`, {
        service: problem === "sttKeyMissing" ? sttService : letterService,
      })}
      open={open}
      onToggle={onToggle}
    >
      <div className="flex flex-col">
        <SettingContainer
          title={t("settings.models.bangla.engine.title")}
          description={t(
            `settings.models.bangla.engine.description.${
              place === "on_device" && onDevice && bangla.usesLetterService
                ? "on_device_letters"
                : (place ?? "not_set")
            }`,
          )}
        >
          <SegmentedControl
            label={t("settings.models.bangla.engine.title")}
            value={place}
            options={(["on_device", "online"] as const).map((value) => ({
              value,
              label: t(`settings.models.bangla.engine.${value}`),
            }))}
            onChange={(next) => void choose(next as Place)}
          />
        </SettingContainer>
      </div>

      {place === "on_device" && <BanglaModels onShowCredits={onShowCredits} />}
      {place === "online" && <HearingService />}
      {/* Only what the current choice uses, not one still being looked at. */}
      {place === engine && bangla.usesLetterService && <LetterService />}
      {place === engine && (!onDevice || bangla.usesLetterService) && (
        <ConnectionDetails />
      )}

      {settings?.debug_mode && (
        <SettingsRowsContext.Provider value={false}>
          <BanglaDiagnosticCard />
        </SettingsRowsContext.Provider>
      )}
    </ModelSection>
  );
};
