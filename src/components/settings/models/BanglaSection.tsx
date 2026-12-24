import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { commands } from "@/bindings";
import { useSettings } from "../../../hooks/useSettings";
import { DraftInput } from "../../ui/DraftInput";
import { SegmentedControl } from "../../ui/SegmentedControl";
import { SettingContainer } from "../../ui/SettingContainer";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { ToggleSwitch } from "../../ui/ToggleSwitch";
import { SettingsRowsContext } from "../../ui/settingsRows";
import { BanglaDiagnosticCard } from "../bangla/BanglaDiagnosticCard";
import { ModelSection } from "./ModelSection";

const STT_PROVIDERS = ["deepgram", "openai"];
const ROMANIZATION_PROVIDERS = ["groq", "gemini", "openai"];

interface BanglaSectionProps {
  open: boolean;
  onToggle: () => void;
}

/**
 * Bangla cloud transcription is deliberately independent from the local models
 * and from English post-processing. This section owns the keys, services and
 * connection details for both of its steps.
 */
export const BanglaSection: React.FC<BanglaSectionProps> = ({
  open,
  onToggle,
}) => {
  const { t } = useTranslation();
  const { settings, refreshSettings, getSetting, updateSetting, isUpdating } =
    useSettings();
  const [showConnection, setShowConnection] = useState(false);

  const sttProvider = settings?.bangla_stt_provider_id ?? "deepgram";
  const sttUsesOpenAi = sttProvider === "openai";
  // OpenAI has one key for both steps, stored with the Romanization keys.
  const sttKey =
    (sttUsesOpenAi
      ? settings?.bangla_romanization_api_keys
      : settings?.bangla_stt_api_keys)?.[sttProvider] ?? "";
  const sttModel = settings?.bangla_stt_models?.[sttProvider] ?? "";
  const romanize = getSetting("bangla_romanization_enabled") ?? true;
  const llmProvider = settings?.bangla_romanization_provider_id ?? "gemini";
  const llmKey = settings?.bangla_romanization_api_keys?.[llmProvider] ?? "";
  const llmModel = settings?.bangla_romanization_models?.[llmProvider] ?? "";
  const service = t(`bangla.romanization.provider.${llmProvider}`);

  const sttService = t(`bangla.provider.${sttProvider}`, {
    defaultValue: sttProvider,
  });
  const sharesKey = romanize && sttUsesOpenAi && llmProvider === "openai";
  const missingService = !sttKey.trim()
    ? sttService
    : romanize && !llmKey.trim()
      ? service
      : null;
  const footer = !sttKey.trim()
    ? t("settings.models.bangla.footer.sttKeyMissing", { service: sttService })
    : missingService
      ? t("settings.models.bangla.footer.llmKeyMissing", { service })
      : t("settings.models.bangla.footer.ready");

  const save = async (
    operation: Promise<{ status: string; error?: string }>,
  ) => {
    try {
      const result = await operation;
      if (result.status === "error") throw new Error(result.error);
    } catch (error) {
      toast.error(t("bangla.errors.save"), { description: String(error) });
    }
    await refreshSettings();
  };

  return (
    <ModelSection
      title="বাংলা"
      using={
        romanize
          ? t("settings.models.bangla.using", {
              first: sttService,
              second: service,
            })
          : sttService
      }
      status={
        missingService
          ? t("settings.models.keyMissing", { service: missingService })
          : t("settings.models.ready")
      }
      problem={missingService !== null}
      footer={footer}
      open={open}
      onToggle={onToggle}
    >
      <SettingsGroup nested title={t("settings.models.bangla.hearing")}>
        <SettingContainer
          title={t("bangla.provider.title")}
          description={t("bangla.provider.description")}
        >
          <SegmentedControl
            label={t("bangla.provider.title")}
            value={sttProvider}
            options={STT_PROVIDERS.map((value) => ({
              value,
              label: t(`bangla.provider.${value}`),
            }))}
            onChange={(provider) =>
              void save(commands.changeBanglaSttProviderSetting(provider))
            }
          />
        </SettingContainer>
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
        {!sttUsesOpenAi && (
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
        )}
      </SettingsGroup>

      {romanize && (
        <SettingsGroup nested title={t("settings.models.bangla.letters")}>
          <SettingContainer
            title={t("bangla.romanization.provider.title")}
            description={t("bangla.romanization.provider.description")}
          >
            <SegmentedControl
              label={t("bangla.romanization.provider.title")}
              value={llmProvider}
              options={ROMANIZATION_PROVIDERS.map((value) => ({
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
          {!sharesKey && (
            <SettingContainer
              title={t("bangla.romanization.apiKey.title", { service })}
              description={t("bangla.romanization.apiKey.description")}
            >
              {/* Keyed by service, so a half-typed key never moves to another. */}
              <DraftInput
                key={llmProvider}
                type="password"
                value={llmKey}
                onSave={(key) =>
                  save(
                    commands.changeBanglaRomanizationApiKeySetting(
                      llmProvider,
                      key,
                    ),
                  )
                }
                placeholder={t("bangla.romanization.apiKey.placeholder")}
              />
            </SettingContainer>
          )}
        </SettingsGroup>
      )}

      <SettingsGroup nested title={t("settings.models.bangla.connection")}>
        <ToggleSwitch
          checked={showConnection}
          onChange={setShowConnection}
          label={t("bangla.connectionDetails.title")}
          description={t("bangla.connectionDetails.description")}
        />
        {showConnection && (
          <>
            {!sttUsesOpenAi && (
              <SettingContainer title={t("bangla.endpoint.title")}>
                <DraftInput
                  value={settings?.bangla_stt_endpoint ?? ""}
                  onSave={(endpoint) =>
                    save(commands.changeBanglaSttEndpointSetting(endpoint))
                  }
                  className="w-80"
                />
              </SettingContainer>
            )}
            <SettingContainer
              title={t("bangla.model.title", { service: sttService })}
            >
              <DraftInput
                key={sttProvider}
                value={sttModel}
                onSave={(model) =>
                  save(commands.changeBanglaSttModelSetting(sttProvider, model))
                }
              />
            </SettingContainer>
            {romanize && (
              <>
                <SettingContainer
                  title={t("bangla.romanization.model.title", { service })}
                >
                  <DraftInput
                    key={llmProvider}
                    value={llmModel}
                    onSave={(model) =>
                      save(
                        commands.changeBanglaRomanizationModelSetting(
                          llmProvider,
                          model,
                        ),
                      )
                    }
                  />
                </SettingContainer>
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
                          commands.changeBanglaRomanizationTimeoutSetting(
                            seconds,
                          ),
                        );
                      }
                    }}
                    className="w-24"
                  />
                </SettingContainer>
              </>
            )}
          </>
        )}
      </SettingsGroup>

      {settings?.debug_mode && (
        <SettingsRowsContext.Provider value={false}>
          <BanglaDiagnosticCard />
        </SettingsRowsContext.Provider>
      )}
    </ModelSection>
  );
};
