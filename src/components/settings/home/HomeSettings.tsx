import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import type { Page } from "../../Sidebar";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { SettingsPage } from "../../ui/SettingsPage";
import { FolderRow } from "../FolderRow";
import { HistoryList } from "./HistoryList";
import { KeepRecordings } from "./KeepRecordings";
import { RouteCards } from "./RouteCards";

interface HomeSettingsProps {
  onOpen: (page: Page) => void;
}

/** How to start talking, and what was said before. */
export const HomeSettings: React.FC<HomeSettingsProps> = ({ onOpen }) => {
  const { t } = useTranslation();
  const [listVersion, setListVersion] = useState(0);

  return (
    <SettingsPage title={t("sidebar.home")}>
      <RouteCards onOpen={onOpen} />
      <HistoryList version={listVersion} />
      <SettingsGroup>
        <KeepRecordings
          onChanged={() => setListVersion((version) => version + 1)}
        />
        <FolderRow
          title={t("settings.history.recordingsFolder.title")}
          description={t("settings.history.recordingsFolder.description")}
          open={commands.openRecordingsFolder}
        />
      </SettingsGroup>
    </SettingsPage>
  );
};
