import React from "react";
import { RefreshCcw } from "lucide-react";
import { useTranslation } from "react-i18next";
import { useSettings } from "@/hooks/useSettings";
import { Alert } from "../../ui/Alert";
import { DraftInput } from "../../ui/DraftInput";
import { Dropdown } from "../../ui/Dropdown";
import { ResetButton } from "../../ui/ResetButton";
import { SettingContainer } from "../../ui/SettingContainer";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { ToggleSwitch } from "../../ui/ToggleSwitch";
import { ShortcutInput } from "../ShortcutInput";
import { CleanUpPrompts } from "./CleanUpPrompts";
import { ModelSelect } from "./ModelSelect";
import { usePostProcessProviderState } from "./usePostProcessProviderState";

/** The service, key and model that clean up the text. */
const CleanUpService: React.FC = () => {
  const { t } = useTranslation();
  const state = usePostProcessProviderState();
  const key = "settings.debug.cleanUp";

  return (
    <>
      <SettingContainer
        title={t(`${key}.service.title`)}
        description={
          state.isAppleProvider ? undefined : t(`${key}.service.description`)
        }
      >
        <Dropdown
          options={state.providerOptions}
          selectedValue={state.selectedProviderId}
          onSelect={state.handleProviderSelect}
        />
      </SettingContainer>
      {state.appleIntelligenceUnavailable && (
        <Alert variant="error" className="mt-3">
          {t(`${key}.appleUnavailable`)}
        </Alert>
      )}
      {state.isCustomProvider && (
        <SettingContainer title={t(`${key}.address`)}>
          <DraftInput
            value={state.baseUrl}
            onSave={state.handleBaseUrlChange}
            placeholder="https://api.openai.com/v1"
            disabled={state.isBaseUrlUpdating}
            className="w-80"
          />
        </SettingContainer>
      )}
      {!state.isAppleProvider && (
        <>
          <SettingContainer
            title={t("settings.serviceKey.title", {
              service: state.selectedProvider?.label ?? "",
            })}
          >
            {/* Keyed by service, so a half-typed key never moves to another. */}
            <DraftInput
              key={state.selectedProviderId}
              type="password"
              value={state.apiKey}
              onSave={state.handleApiKeyChange}
              placeholder={t("settings.serviceKey.placeholder")}
              disabled={state.isApiKeyUpdating}
            />
          </SettingContainer>
          <SettingContainer
            stacked
            title={t(`${key}.model.title`)}
            description={t(`${key}.model.description`)}
          >
            <div className="flex items-center gap-2">
              <ModelSelect
                value={state.model}
                options={state.modelOptions}
                disabled={state.isModelUpdating}
                isLoading={state.isFetchingModels}
                placeholder={t(`${key}.model.placeholder`)}
                onSelect={state.handleModelSelect}
                onCreate={state.handleModelCreate}
                onBlur={() => {}}
                className="min-w-0 flex-1"
              />
              <ResetButton
                onClick={state.handleRefreshModels}
                disabled={state.isFetchingModels}
                ariaLabel={t(`${key}.model.refresh`)}
                className="flex h-10 w-10 items-center justify-center"
              >
                <RefreshCcw
                  className={`h-4 w-4 ${state.isFetchingModels ? "animate-spin" : ""}`}
                />
              </ResetButton>
            </div>
          </SettingContainer>
        </>
      )}
    </>
  );
};

/**
 * An AI service that fixes English text, started with its own shortcut. On
 * the Debug page because it is not ready for everyone: without a model or
 * instructions it does nothing and does not say so.
 */
export const AiCleanUp: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const enabled = getSetting("post_process_enabled") ?? false;

  return (
    <SettingsGroup title={t("settings.debug.cleanUp.title")}>
      <ToggleSwitch
        label={t("settings.debug.cleanUp.toggle.label")}
        description={t("settings.debug.cleanUp.toggle.description")}
        checked={enabled}
        onChange={(next) => void updateSetting("post_process_enabled", next)}
        isUpdating={isUpdating("post_process_enabled")}
      />
      {enabled && (
        <>
          <ShortcutInput shortcutId="transcribe_with_post_process" />
          <CleanUpService />
          <CleanUpPrompts />
        </>
      )}
    </SettingsGroup>
  );
};
