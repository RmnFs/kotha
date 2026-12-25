import React from "react";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import { useBangla } from "@/hooks/useBangla";
import { useDeviceName } from "@/hooks/useDeviceName";
import { usePlace, type Place } from "@/hooks/usePlace";
import { useSave } from "@/hooks/useSave";
import { useSettings } from "@/hooks/useSettings";
import { formatBytes } from "@/lib/utils/format";
import { AdvancedSection } from "../../ui/AdvancedSection";
import { ChoiceCards } from "../../ui/ChoiceCards";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { SettingsPage } from "../../ui/SettingsPage";
import { ServiceKey } from "../services/ServiceKey";
import { HearingService, LetterService } from "./BanglaAdvanced";
import { BanglaModelRow, BanglaModels } from "./BanglaModels";

interface BanglaSettingsProps {
  /** Open About at its credits. */
  onShowCredits: () => void;
}

/** Two questions: how Bangla is written, and where it runs. */
export const BanglaSettings: React.FC<BanglaSettingsProps> = ({
  onShowCredits,
}) => {
  const { t } = useTranslation();
  const device = useDeviceName();
  const save = useSave();
  const { updateSetting, isUpdating } = useSettings();
  const bangla = useBangla();
  const { engine, letters, models, pendingModel, sttProvider } = bangla;

  const chosenModel = models.find((model) => model.model === bangla.localModel);
  const wantedModel =
    models.find((model) => model.model === pendingModel) ?? chosenModel;
  const usableModel = chosenModel?.is_downloaded
    ? chosenModel
    : models.find((model) => model.is_downloaded);
  const hasKey = Boolean(bangla.sttKey.trim());
  const worksOnDevice = bangla.onDevice && Boolean(chosenModel?.is_downloaded);

  const { place, waiting, choose } = usePlace(
    // A model being downloaded is already chosen; Bangla moves when it is done.
    pendingModel ? "on_device" : engine === "not_set" ? null : engine,
    {
      on_device: Boolean(usableModel),
      // Nothing to protect if Bangla does not work here either. Moving at once
      // lets the pill name the key that is missing.
      online: hasKey || !worksOnDevice,
    },
    (next) =>
      save(
        next === "online"
          ? commands.useBanglaOnline()
          : commands.useBanglaModel(usableModel!.model),
      ),
  );

  const plan = place && bangla.planFor(place);
  const problem = plan ? plan.problem : "notSetUp";
  const stillOnline = place === "on_device" && engine === "online" && hasKey;

  const status = {
    notSetUp: t("settings.status.notSetUp"),
    downloading: t("settings.status.downloading", {
      percentage: bangla.downloadPercentage,
    }),
    missing: t("settings.status.downloadNeeded"),
    sttKeyMissing: t("settings.status.keyMissing", {
      service: bangla.sttService,
    }),
    chooseService: t("settings.status.chooseService"),
    llmKeyMissing: t("settings.status.keyMissing", {
      service: bangla.letterService,
    }),
    ready: t("settings.status.ready"),
  }[problem ?? "ready"];

  let note: string;
  if (problem === "notSetUp") {
    note = t("settings.bangla.note.notSetUp");
  } else if (problem === "sttKeyMissing") {
    note = t(
      `settings.bangla.note.${waiting && worksOnDevice ? "keyMissingStillHere" : "keyMissing"}`,
      { service: bangla.sttService, device },
    );
  } else if (problem === "missing" || problem === "downloading") {
    note = t(
      `settings.bangla.note.${stillOnline ? "modelMissingStillOnline" : "modelMissing"}`,
      { device },
    );
  } else {
    const separateService =
      plan?.usesLetterService &&
      bangla.letterProvider &&
      (place === "on_device" || bangla.letterProvider !== sttProvider);
    note = [
      place === "online"
        ? t("settings.privacy.voiceGoesTo", { service: bangla.sttService })
        : t("settings.privacy.voiceStays", { device }),
      separateService &&
        t(
          `settings.privacy.${place === "online" ? "thenTextGoesTo" : "onlyTextGoesTo"}`,
          { service: bangla.letterService },
        ),
      problem === "chooseService" && t("settings.bangla.note.chooseService"),
      problem === "llmKeyMissing" && t("settings.bangla.note.lettersNeedKey"),
      !problem && t("settings.bangla.note.limit"),
    ]
      .filter(Boolean)
      .join(" ");
  }

  const onlineNames = bangla
    .planFor("online")
    .services.map((id) => t(`common.services.${id}`));
  const modelNote = usableModel
    ? t("settings.place.downloaded")
    : bangla.downloading
      ? t("settings.status.downloading", {
          percentage: bangla.downloadPercentage,
        })
      : wantedModel &&
        t("settings.place.download", {
          size: formatBytes(wantedModel.size_bytes),
        });

  const keyDescription = (service: string) => {
    const hears = place === "online" && service === sttProvider;
    const writes = plan?.usesLetterService && service === bangla.letterProvider;
    return t(
      `settings.bangla.key.${hears && writes ? "both" : hears ? "hears" : "writes"}`,
    );
  };

  return (
    <SettingsPage
      title="বাংলা"
      status={{
        text: status,
        state: !problem
          ? "ready"
          : problem === "notSetUp" || problem === "downloading"
            ? "waiting"
            : "problem",
      }}
    >
      <SettingsGroup title={t("settings.bangla.script.title")}>
        <ChoiceCards
          label={t("settings.bangla.script.title")}
          value={letters ? "letters" : "script"}
          options={["letters", "script"].map((value) => ({
            value,
            label: t(`settings.bangla.script.${value}`),
            text: t(`settings.bangla.script.example.${value}`),
          }))}
          onChange={(next) =>
            void updateSetting(
              "bangla_romanization_enabled",
              next === "letters",
            )
          }
          disabled={isUpdating("bangla_romanization_enabled")}
        />
      </SettingsGroup>

      <SettingsGroup title={t("settings.place.title")}>
        <ChoiceCards
          label={t("settings.place.title")}
          value={place}
          options={[
            {
              value: "on_device",
              label: t("settings.place.onDevice", { device }),
              text: t(
                `settings.place.${bangla.planFor("on_device").usesLetterService ? "privateVoice" : "private"}`,
              ),
              note: modelNote || undefined,
            },
            {
              value: "online",
              label: t("settings.place.online"),
              text: t("settings.place.needsKey", { count: onlineNames.length }),
              note: t("settings.place.uses", {
                services: onlineNames.join(t("common.and")),
              }),
            },
          ]}
          onChange={(next) => choose(next as Place)}
        />
        {(problem === "missing" || problem === "downloading") &&
          wantedModel && (
            <BanglaModelRow
              model={wantedModel}
              name={t("settings.bangla.download")}
            />
          )}
        {/* Groq is gone, so someone who used it has to choose again. */}
        {problem === "chooseService" && place && (
          <LetterService place={place} />
        )}
        {plan?.services.map((service) => (
          <ServiceKey
            key={service}
            service={service}
            description={keyDescription(service)}
          />
        ))}
        <p className="pt-3 text-sm text-mid-gray" aria-live="polite">
          {note}
        </p>
      </SettingsGroup>

      {place && (
        <AdvancedSection>
          {place === "online" ? (
            <HearingService />
          ) : (
            <BanglaModels onShowCredits={onShowCredits} />
          )}
          {letters && problem !== "chooseService" && (
            <SettingsGroup title={t("settings.bangla.letters.title")}>
              <LetterService place={place} />
            </SettingsGroup>
          )}
        </AdvancedSection>
      )}
    </SettingsPage>
  );
};
