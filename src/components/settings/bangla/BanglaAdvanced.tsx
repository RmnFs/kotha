import React from "react";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import { useBangla } from "@/hooks/useBangla";
import { useOsType } from "@/hooks/useOsType";
import type { Place } from "@/hooks/usePlace";
import { useSave } from "@/hooks/useSave";
import { useSettings } from "@/hooks/useSettings";
import { HEARING_SERVICES, LETTER_SERVICES } from "@/lib/constants/services";
import { SegmentedControl } from "../../ui/SegmentedControl";
import { SettingContainer } from "../../ui/SettingContainer";
import { SettingsGroup } from "../../ui/SettingsGroup";

/** Which service hears Bangla online, and when it gets the audio. */
export const HearingService: React.FC = () => {
  const { t } = useTranslation();
  const save = useSave();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const { sttProvider } = useBangla();

  return (
    <SettingsGroup title={t("settings.bangla.hearing.title")}>
      <SettingContainer
        title={t("settings.bangla.hearing.service")}
        description={t("settings.bangla.hearing.description")}
      >
        <SegmentedControl
          label={t("settings.bangla.hearing.title")}
          value={sttProvider}
          options={HEARING_SERVICES.map((value) => ({
            value,
            label: t(`common.services.${value}`),
          }))}
          onChange={(provider) =>
            void save(commands.changeBanglaSttProviderSetting(provider))
          }
        />
      </SettingContainer>
      {sttProvider === "deepgram" && (
        <SettingContainer
          title={t("settings.bangla.mode.title")}
          description={t("settings.bangla.mode.description")}
        >
          <SegmentedControl
            label={t("settings.bangla.mode.title")}
            value={getSetting("bangla_stt_mode") ?? "batch"}
            options={(["batch", "streaming"] as const).map((value) => ({
              value,
              label: t(`settings.bangla.mode.${value}`),
            }))}
            onChange={(mode) =>
              void updateSetting(
                "bangla_stt_mode",
                mode as "batch" | "streaming",
              )
            }
            disabled={isUpdating("bangla_stt_mode")}
          />
        </SettingContainer>
      )}
    </SettingsGroup>
  );
};

/** Who writes Bangla in English letters: Flex on this device, or a service. */
export const LetterService: React.FC<{ place: Place }> = ({ place }) => {
  const { t } = useTranslation();
  const osType = useOsType();
  const save = useSave();
  const { localModel, flexWritesLetters, letterProvider } = useBangla();
  const flexCanWrite = place === "on_device" && localModel !== "sravaani";
  const byFlex = flexCanWrite && flexWritesLetters;

  const choose = async (next: string) => {
    if (next === "on_device") {
      await save(commands.changeBanglaLettersOnlineSetting(false));
      return;
    }
    const saved = await save(
      commands.changeBanglaRomanizationProviderSetting(next),
    );
    if (saved && flexCanWrite) {
      await save(commands.changeBanglaLettersOnlineSetting(true));
    }
  };

  return (
    <SettingContainer
      title={t("settings.bangla.letters.by")}
      description={t(
        `settings.bangla.letters.description.${byFlex ? "flex" : letterProvider ? "service" : "retired"}`,
      )}
    >
      <SegmentedControl
        label={t("settings.bangla.letters.by")}
        value={byFlex ? "on_device" : letterProvider}
        options={[
          ...(flexCanWrite
            ? [
                {
                  value: "on_device",
                  label: t("settings.place.short", { context: osType }),
                },
              ]
            : []),
          ...LETTER_SERVICES.map((value) => ({
            value,
            label: t(`common.services.${value}`),
          })),
        ]}
        onChange={(next) => void choose(next)}
      />
    </SettingContainer>
  );
};
