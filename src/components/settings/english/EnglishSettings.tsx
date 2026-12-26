import React from "react";
import { useTranslation } from "react-i18next";
import { commands, MAX_ENGLISH_MINUTES } from "@/bindings";
import { useDeviceName } from "@/hooks/useDeviceName";
import { useEnglish } from "@/hooks/useEnglish";
import { usePlace, type Place } from "@/hooks/usePlace";
import { useSave } from "@/hooks/useSave";
import { useSettings } from "@/hooks/useSettings";
import { HEARING_SERVICES } from "@/lib/constants/services";
import { AdvancedSection } from "../../ui/AdvancedSection";
import { ChoiceCards } from "../../ui/ChoiceCards";
import { SegmentedControl } from "../../ui/SegmentedControl";
import { SettingContainer } from "../../ui/SettingContainer";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { SettingsPage } from "../../ui/SettingsPage";
import { ToggleSwitch } from "../../ui/ToggleSwitch";
import { CustomWords } from "../CustomWords";
import { ServiceKey } from "../services/ServiceKey";
import { EnglishModelList } from "./EnglishModelList";
import { EnglishStyles } from "./EnglishStyles";
import { OtherLanguages } from "./OtherLanguages";

/** Where English runs, which model or service hears it, and special words. */
export const EnglishSettings: React.FC = () => {
  const { t } = useTranslation();
  const device = useDeviceName();
  const save = useSave();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const english = useEnglish();
  const { activeModel, service, serviceName, keyMissing } = english;

  const { place, waiting, choose } = usePlace(
    english.online ? "online" : "on_device",
    {
      // Nothing to protect if English does not work where it is now.
      on_device: Boolean(activeModel) || keyMissing,
      online: !keyMissing || !activeModel,
    },
    (next) => save(commands.changeEnglishEngineSetting(next)),
  );
  const online = place === "online";
  const problem = english.problemFor(online);

  const status = {
    notSetUp: t("settings.status.notSetUp"),
    keyMissing: t("settings.status.keyMissing", { service: serviceName }),
    missing: t("settings.status.downloadNeeded"),
    downloading: t("settings.status.downloading", {
      percentage: english.downloadPercentage,
    }),
    ready: t("settings.status.ready"),
  }[problem ?? "ready"];

  const limit = t("settings.english.note.limit", {
    minutes: MAX_ENGLISH_MINUTES,
  });
  const note =
    problem === "keyMissing"
      ? t(
          `settings.english.note.${waiting ? "keyMissingStillHere" : "keyMissing"}`,
          { service: serviceName, device },
        )
      : problem
        ? t(
            `settings.english.note.${waiting ? "modelMissingStillOnline" : "modelMissing"}`,
            { device },
          )
        : `${
            online
              ? t("settings.privacy.voiceGoesTo", { service: serviceName })
              : t("settings.privacy.voiceStays", { device })
          } ${limit}`;

  return (
    <SettingsPage
      title={t("sidebar.english")}
      status={{
        text: status,
        state: !problem
          ? "ready"
          : problem === "notSetUp" || problem === "downloading"
            ? "waiting"
            : "problem",
      }}
    >
      <SettingsGroup title={t("settings.place.title")}>
        <ChoiceCards
          label={t("settings.place.title")}
          value={place}
          options={[
            {
              value: "on_device",
              label: t("settings.place.onDevice", { device }),
              text: t("settings.place.private"),
            },
            {
              value: "online",
              label: t("settings.place.online"),
              text: t("settings.place.needsKey", { count: 1 }),
            },
          ]}
          onChange={(next) => choose(next as Place)}
        />
        {online && (
          <>
            <SettingContainer
              title={t("settings.english.service.title")}
              description={t(`settings.english.service.${service}`)}
            >
              <SegmentedControl
                label={t("settings.english.service.title")}
                value={service}
                options={HEARING_SERVICES.map((value) => ({
                  value,
                  label: t(`common.services.${value}`),
                }))}
                onChange={(next) =>
                  void save(commands.changeEnglishSttProviderSetting(next))
                }
              />
            </SettingContainer>
            <ServiceKey
              key={service}
              service={service}
              description={t("settings.english.sharedKey")}
            />
          </>
        )}
        <p className="pt-3 text-sm text-mid-gray" aria-live="polite">
          {note}
        </p>
      </SettingsGroup>

      {!online && (
        <SettingsGroup title={t("settings.english.styles.title")}>
          <EnglishStyles />
        </SettingsGroup>
      )}

      <SettingsGroup title={t("settings.english.words.title")}>
        <CustomWords />
        <ToggleSwitch
          label={t("settings.english.words.fillers")}
          checked={getSetting("filler_word_removal_enabled") ?? true}
          onChange={(enabled) =>
            void updateSetting("filler_word_removal_enabled", enabled)
          }
          isUpdating={isUpdating("filler_word_removal_enabled")}
        />
      </SettingsGroup>

      {/* Online has nothing more to choose. */}
      {!online && (
        <AdvancedSection>
          <EnglishModelList />
          {activeModel && <OtherLanguages model={activeModel} />}
        </AdvancedSection>
      )}
    </SettingsPage>
  );
};
