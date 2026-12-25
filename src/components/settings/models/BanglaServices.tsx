import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { commands } from "@/bindings";
import { LETTER_SERVICES, useBangla } from "@/hooks/useBangla";
import { useSettings } from "@/hooks/useSettings";
import { DraftInput } from "../../ui/DraftInput";
import { SegmentedControl } from "../../ui/SegmentedControl";
import { SettingContainer } from "../../ui/SettingContainer";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { ToggleSwitch } from "../../ui/ToggleSwitch";

/** Services that can turn speech into text, for Bangla and English. */
export const HEARING_SERVICES = ["openai", "deepgram"];

/** Runs a settings command, shows `errorKey` if it fails, and reloads. */
export const useSave = (errorKey = "bangla.errors.save") => {
  const { t } = useTranslation();
  const { refreshSettings } = useSettings();
  return async (operation: Promise<{ status: string; error?: string }>) => {
    try {
      const result = await operation;
      if (result.status === "error") throw new Error(result.error);
    } catch (error) {
      toast.error(t(errorKey), { description: String(error) });
    }
    await refreshSettings();
  };
};

/** The key for the service that hears Bangla online. */
export const HearingService: React.FC = () => {
  const { t } = useTranslation();
  const save = useSave();
  const { sttProvider, sttService, sttKey, letters, letterProvider } =
    useBangla();
  const sharesKey =
    letters && sttProvider === "openai" && letterProvider === "openai";

  return (
    <SettingsGroup nested title={t("settings.models.bangla.hearing")}>
      <SettingContainer
        title={t("bangla.apiKey.title", { service: sttService })}
        description={t("bangla.apiKey.description", {
          service: sttService,
          context: sharesKey ? "shared" : undefined,
        })}
      >
        {/* Keyed by service, so a half-typed key never moves to another. */}
        <DraftInput
          key={sttProvider}
          type="password"
          value={sttKey}
          onSave={(key) =>
            save(commands.changeBanglaSttApiKeySetting(sttProvider, key))
          }
          placeholder={t("bangla.apiKey.placeholder")}
        />
      </SettingContainer>
    </SettingsGroup>
  );
};

/** Which service writes English letters, and its key. */
export const LetterService: React.FC = () => {
  const { t } = useTranslation();
  const save = useSave();
  const { onDevice, sttProvider, letterProvider, letterService, letterKey } =
    useBangla();
  const sharesKey =
    !onDevice && sttProvider === "openai" && letterProvider === "openai";

  return (
    <SettingsGroup nested title={t("settings.models.bangla.letters")}>
      <SettingContainer
        title={t("bangla.romanization.provider.title")}
        description={
          letterProvider
            ? t("bangla.romanization.provider.description")
            : t("settings.models.bangla.retired")
        }
      >
        <SegmentedControl
          label={t("bangla.romanization.provider.title")}
          value={letterProvider}
          options={LETTER_SERVICES.map((value) => ({
            value,
            label: t(`bangla.romanization.provider.${value}`),
          }))}
          onChange={(provider) =>
            void save(
              commands.changeBanglaRomanizationProviderSetting(provider),
            )
          }
        />
      </SettingContainer>
      {letterProvider && !sharesKey && (
        <SettingContainer
          title={t("bangla.romanization.apiKey.title", {
            service: letterService,
          })}
          description={
            onDevice && !letterKey.trim()
              ? t("settings.models.bangla.flexHint")
              : t("bangla.romanization.apiKey.description")
          }
        >
          {/* Keyed by service, so a half-typed key never moves to another. */}
          <DraftInput
            key={letterProvider}
            type="password"
            value={letterKey}
            onSave={(key) =>
              save(
                commands.changeBanglaRomanizationApiKeySetting(
                  letterProvider,
                  key,
                ),
              )
            }
            placeholder={t("bangla.romanization.apiKey.placeholder")}
          />
        </SettingContainer>
      )}
    </SettingsGroup>
  );
};

/** Rarely needed: the hearing service, model names, address and time limit. */
export const ConnectionDetails: React.FC = () => {
  const { t } = useTranslation();
  const save = useSave();
  const { settings, getSetting, updateSetting, isUpdating } = useSettings();
  const {
    onDevice,
    sttProvider,
    sttService,
    usesLetterService,
    letterProvider,
    letterService,
  } = useBangla();
  const [open, setOpen] = useState(false);

  return (
    <SettingsGroup nested title={t("settings.models.bangla.connection")}>
      <ToggleSwitch
        checked={open}
        onChange={setOpen}
        label={t("bangla.connectionDetails.title")}
        description={t("bangla.connectionDetails.description")}
      />
      {open && !onDevice && (
        <>
          <SettingContainer
            title={t("bangla.provider.title")}
            description={t("bangla.provider.description")}
          >
            <SegmentedControl
              label={t("bangla.provider.title")}
              value={sttProvider}
              options={HEARING_SERVICES.map((value) => ({
                value,
                label: t(`bangla.provider.${value}`),
              }))}
              onChange={(provider) =>
                void save(commands.changeBanglaSttProviderSetting(provider))
              }
            />
          </SettingContainer>
          {sttProvider === "deepgram" && (
            <>
              <SettingContainer
                title={t("bangla.mode.title")}
                description={t("bangla.mode.description")}
              >
                <SegmentedControl
                  label={t("bangla.mode.title")}
                  value={getSetting("bangla_stt_mode") ?? "batch"}
                  options={[
                    { value: "batch", label: t("bangla.mode.batch") },
                    { value: "streaming", label: t("bangla.mode.streaming") },
                  ]}
                  onChange={(mode) =>
                    void updateSetting(
                      "bangla_stt_mode",
                      mode as "batch" | "streaming",
                    )
                  }
                  disabled={isUpdating("bangla_stt_mode")}
                />
              </SettingContainer>
              <SettingContainer title={t("bangla.endpoint.title")}>
                <DraftInput
                  value={settings?.bangla_stt_endpoint ?? ""}
                  onSave={(endpoint) =>
                    save(commands.changeBanglaSttEndpointSetting(endpoint))
                  }
                  className="w-80"
                />
              </SettingContainer>
            </>
          )}
          <SettingContainer
            title={t("bangla.model.title", { service: sttService })}
          >
            <DraftInput
              key={sttProvider}
              value={settings?.bangla_stt_models?.[sttProvider] ?? ""}
              onSave={(model) =>
                save(commands.changeBanglaSttModelSetting(sttProvider, model))
              }
            />
          </SettingContainer>
        </>
      )}
      {open && usesLetterService && (
        <>
          {letterProvider && (
            <SettingContainer
              title={t("bangla.romanization.model.title", {
                service: letterService,
              })}
            >
              <DraftInput
                key={letterProvider}
                value={
                  settings?.bangla_romanization_models?.[letterProvider] ?? ""
                }
                onSave={(model) =>
                  save(
                    commands.changeBanglaRomanizationModelSetting(
                      letterProvider,
                      model,
                    ),
                  )
                }
              />
            </SettingContainer>
          )}
          <SettingContainer
            title={t("bangla.romanization.timeout.title")}
            description={t("bangla.romanization.timeout.description")}
          >
            <DraftInput
              type="number"
              min={5}
              max={120}
              value={String(
                settings?.bangla_romanization_timeout_seconds ?? 45,
              )}
              onSave={(text) => {
                const seconds = Number(text);
                if (text.trim() && Number.isInteger(seconds)) {
                  return save(
                    commands.changeBanglaRomanizationTimeoutSetting(seconds),
                  );
                }
              }}
              className="w-24"
            />
          </SettingContainer>
        </>
      )}
    </SettingsGroup>
  );
};
