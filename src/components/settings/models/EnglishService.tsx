import React from "react";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import { useEnglish } from "@/hooks/useEnglish";
import { DraftInput } from "../../ui/DraftInput";
import { SegmentedControl } from "../../ui/SegmentedControl";
import { SettingContainer } from "../../ui/SettingContainer";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { HEARING_SERVICES, useSave } from "./BanglaServices";

/** Which service hears English online, and its key. */
export const EnglishService: React.FC = () => {
  const { t } = useTranslation();
  const save = useSave("english.errors.save");
  const { provider, service, key } = useEnglish();

  return (
    <SettingsGroup nested title={t("settings.models.english.hearing")}>
      <SettingContainer
        title={t("settings.models.english.service.title")}
        description={t(`settings.models.english.service.${provider}`)}
      >
        <SegmentedControl
          label={t("settings.models.english.service.title")}
          value={provider}
          options={HEARING_SERVICES.map((value) => ({
            value,
            label: t(`bangla.provider.${value}`),
          }))}
          onChange={(next) =>
            void save(commands.changeEnglishSttProviderSetting(next))
          }
        />
      </SettingContainer>
      <SettingContainer
        title={t("bangla.apiKey.title", { service })}
        description={t("settings.models.english.keyDescription", { service })}
      >
        {/* Keyed by service, so a half-typed key never moves to another. */}
        <DraftInput
          key={provider}
          type="password"
          value={key}
          onSave={(next) =>
            save(commands.changeBanglaSttApiKeySetting(provider, next))
          }
          placeholder={t("bangla.apiKey.placeholder")}
        />
      </SettingContainer>
    </SettingsGroup>
  );
};
