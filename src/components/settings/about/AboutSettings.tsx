import React, { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { getVersion } from "@tauri-apps/api/app";
import { openUrl } from "@tauri-apps/plugin-opener";
import { commands } from "@/bindings";
import { useBangla } from "@/hooks/useBangla";
import { useDeviceName } from "@/hooks/useDeviceName";
import { useEnglish } from "@/hooks/useEnglish";
import { useOsType } from "@/hooks/useOsType";
import { useSettings } from "@/hooks/useSettings";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { SettingsPage } from "../../ui/SettingsPage";
import { SettingContainer } from "../../ui/SettingContainer";
import { Button } from "../../ui/Button";
import { ToggleSwitch } from "../../ui/ToggleSwitch";
import { FolderRow } from "../FolderRow";
import { ShowWhatsNewOnUpdate } from "../ShowWhatsNewOnUpdate";

const CREDITS = [
  { id: "flex", url: "https://huggingface.co/rmnfs/kotha-bangla-flex" },
  { id: "sravaani", url: "https://huggingface.co/rmnfs/kotha-bangla-sravaani" },
  {
    id: "transcribeCpp",
    url: "https://github.com/handy-computer/transcribe.cpp",
  },
  { id: "handy", url: "https://github.com/cjpais/Handy" },
];

interface InfoRowProps {
  title: string;
  description?: string;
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

interface AboutSettingsProps {
  /** Start at the credits, for the link under the Bangla models. */
  showCredits?: boolean;
}

export const AboutSettings: React.FC<AboutSettingsProps> = ({
  showCredits = false,
}) => {
  const { t } = useTranslation();
  const device = useDeviceName();
  const osType = useOsType();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const bangla = useBangla();
  const english = useEnglish();
  const [version, setVersion] = useState("");
  const credits = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (showCredits) credits.current?.scrollIntoView();
  }, [showCredits]);

  const voice = (online: boolean, service: string) =>
    online
      ? t("settings.privacy.voiceGoesTo", { service })
      : t("settings.privacy.voiceStays", { device });
  const banglaPrivacy =
    bangla.engine === "not_set"
      ? t("settings.status.notSetUp")
      : [
          voice(!bangla.onDevice, bangla.sttService),
          bangla.usesLetterService &&
            bangla.letterProvider &&
            (bangla.onDevice || bangla.letterProvider !== bangla.sttProvider) &&
            t(
              `settings.privacy.${bangla.onDevice ? "onlyTextGoesTo" : "thenTextGoesTo"}`,
              { service: bangla.letterService },
            ),
        ]
          .filter(Boolean)
          .join(" ");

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
        <InfoRow title="বাংলা" description={banglaPrivacy} />
        <InfoRow
          title={t("sidebar.english")}
          description={voice(english.online, english.serviceName)}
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

      {/* The Flex licence requires its line to be at least as prominent as any
          other credit, so they all use the same row and are always visible. */}
      <div ref={credits}>
        <SettingsGroup title={t("settings.about.groups.credits")}>
          {CREDITS.map(({ id, url }) => (
            <InfoRow
              key={id}
              title={t(`settings.about.acknowledgments.${id}.title`)}
              description={t(
                `settings.about.acknowledgments.${id}.description`,
              )}
              url={url}
            />
          ))}
        </SettingsGroup>
      </div>

      <SettingsGroup title={t("settings.about.groups.debug")}>
        <ToggleSwitch
          label={t("settings.about.debug.label")}
          description={t("settings.about.debug.description", {
            keys: t("settings.about.debug.keys", { context: osType }),
          })}
          checked={getSetting("debug_mode") ?? false}
          onChange={(enabled) => void updateSetting("debug_mode", enabled)}
          isUpdating={isUpdating("debug_mode")}
        />
      </SettingsGroup>
    </SettingsPage>
  );
};
