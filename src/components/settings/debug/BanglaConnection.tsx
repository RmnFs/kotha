import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import { useSave } from "@/hooks/useSave";
import { useSettings } from "@/hooks/useSettings";
import { HEARING_SERVICES, LETTER_SERVICES } from "@/lib/constants/services";
import { Button } from "../../ui/Button";
import { DraftInput } from "../../ui/DraftInput";
import { SettingContainer } from "../../ui/SettingContainer";
import { SettingsGroup } from "../../ui/SettingsGroup";

const KEY = "settings.debug.connection";

/** The address, model names and time limit of the online services. */
export const BanglaConnection: React.FC = () => {
  const { t } = useTranslation();
  const save = useSave();
  const { settings } = useSettings();
  const [reset, setReset] = useState(false);

  return (
    <SettingsGroup title={t(`${KEY}.title`)}>
      <SettingContainer
        title={t(`${KEY}.address.title`)}
        description={t(`${KEY}.address.description`)}
      >
        <DraftInput
          value={settings?.bangla_stt_endpoint ?? ""}
          onSave={async (address) => {
            await save(commands.changeBanglaSttEndpointSetting(address));
          }}
          className="w-80"
        />
      </SettingContainer>
      {HEARING_SERVICES.map((id) => (
        <SettingContainer
          key={id}
          title={t(`${KEY}.hearingModel`, {
            service: t(`common.services.${id}`),
          })}
        >
          <DraftInput
            value={settings?.bangla_stt_models?.[id] ?? ""}
            onSave={async (model) => {
              await save(commands.changeBanglaSttModelSetting(id, model));
            }}
          />
        </SettingContainer>
      ))}
      {LETTER_SERVICES.map((id) => (
        <SettingContainer
          key={id}
          title={t(`${KEY}.lettersModel`, {
            service: t(`common.services.${id}`),
          })}
        >
          <DraftInput
            value={settings?.bangla_romanization_models?.[id] ?? ""}
            onSave={async (model) => {
              await save(
                commands.changeBanglaRomanizationModelSetting(id, model),
              );
            }}
          />
        </SettingContainer>
      ))}
      <SettingContainer
        title={t(`${KEY}.timeout.title`)}
        description={t(`${KEY}.timeout.description`)}
      >
        <DraftInput
          type="number"
          min={5}
          max={120}
          value={String(settings?.bangla_romanization_timeout_seconds ?? 45)}
          onSave={async (text) => {
            const seconds = Number(text);
            if (text.trim() && Number.isInteger(seconds)) {
              await save(
                commands.changeBanglaRomanizationTimeoutSetting(seconds),
              );
            }
          }}
          className="w-24"
        />
      </SettingContainer>
      <SettingContainer
        title={t(`${KEY}.reset.title`)}
        description={t(`${KEY}.reset.description`)}
      >
        <Button
          variant="secondary"
          size="row"
          className="min-w-22"
          onClick={async () => {
            if (!(await save(commands.resetBanglaConnectionSettings()))) return;
            setReset(true);
            setTimeout(() => setReset(false), 2000);
          }}
        >
          {t(`${KEY}.reset.${reset ? "done" : "button"}`)}
        </Button>
      </SettingContainer>
    </SettingsGroup>
  );
};
