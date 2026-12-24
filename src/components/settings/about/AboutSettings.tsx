import React, { useState, useEffect } from "react";
import { useTranslation } from "react-i18next";
import { getVersion } from "@tauri-apps/api/app";
import { openUrl } from "@tauri-apps/plugin-opener";
import { commands } from "@/bindings";
import { useOsType } from "@/hooks/useOsType";
import { useSettings } from "@/hooks/useSettings";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { SettingsPage } from "../../ui/SettingsPage";
import { SettingContainer } from "../../ui/SettingContainer";
import { Button } from "../../ui/Button";
import { FolderRow } from "../FolderRow";
import { ShowWhatsNewOnUpdate } from "../ShowWhatsNewOnUpdate";

interface InfoRowProps {
  title: string;
  description: string;
  value?: string;
  url?: string;
}

const InfoRow: React.FC<InfoRowProps> = ({
  title,
  description,
  value,
  url,
}) => {
  const { t } = useTranslation();
  return (
    <SettingContainer title={title} description={description}>
      {value && <span className="text-base font-semibold">{value}</span>}
      {url && (
        <Button
          variant="secondary"
          size="row"
          className="min-w-22"
          aria-label={`${t("common.view")}: ${title}`}
          onClick={() => void openUrl(url)}
        >
          {t("common.view")}
        </Button>
      )}
    </SettingContainer>
  );
};

export const AboutSettings: React.FC = () => {
  const { t } = useTranslation();
  const osType = useOsType();
  const { getSetting } = useSettings();
  const romanize = getSetting("bangla_romanization_enabled") ?? true;
  const banglaService = t(
    `bangla.provider.${getSetting("bangla_stt_provider_id") ?? "deepgram"}`,
  );
  const [version, setVersion] = useState("");

  useEffect(() => {
    getVersion()
      .then(setVersion)
      .catch((error) => console.error("Failed to get app version:", error));
  }, []);

  return (
    <SettingsPage title={t("sidebar.about")}>
      <SettingsGroup title={t("settings.about.groups.kotha")}>
        <InfoRow
          title={t("settings.about.version.title")}
          description={t("settings.about.version.description")}
          value={version}
        />
        <ShowWhatsNewOnUpdate />
        <InfoRow
          title={t("settings.about.sourceCode.title")}
          description={t("settings.about.sourceCode.description")}
          url="https://github.com/RmnFs/kotha"
        />
      </SettingsGroup>

      <SettingsGroup title={t("settings.about.groups.privacy")}>
        <InfoRow
          title={t("settings.general.languages.english")}
          description={t("settings.about.privacy.english", { context: osType })}
          value={t("settings.about.privacy.offline")}
        />
        <InfoRow
          title={t("settings.general.languages.bangla")}
          description={t(
            `settings.about.privacy.${romanize ? "bangla" : "banglaScript"}`,
            { service: banglaService },
          )}
          value={t("settings.about.privacy.online")}
        />
      </SettingsGroup>

      <SettingsGroup title={t("settings.about.groups.files")}>
        <FolderRow
          title={t("settings.about.appDataDirectory.title")}
          description={t("settings.about.appDataDirectory.description")}
          open={commands.openAppDataDir}
        />
        <FolderRow
          title={t("settings.about.logDirectory.title")}
          description={t("settings.about.logDirectory.description")}
          open={commands.openLogDir}
        />
      </SettingsGroup>

      <SettingsGroup title={t("settings.about.groups.credits")}>
        <InfoRow
          title={t("settings.about.acknowledgments.handy.title")}
          description={t("settings.about.acknowledgments.handy.description")}
          url="https://github.com/cjpais/Handy"
        />
        <InfoRow
          title={t("settings.about.acknowledgments.ggml.title")}
          description={t("settings.about.acknowledgments.ggml.description", {
            context: osType,
          })}
        />
      </SettingsGroup>
    </SettingsPage>
  );
};
