import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { useModelStore } from "@/stores/modelStore";
import { SettingsPage } from "../../ui/SettingsPage";
import { BanglaSection } from "./BanglaSection";
import { EnglishSection } from "./EnglishSection";

interface ModelsSettingsProps {
  /** Open the বাংলা section, for the menu bar's setup warning. */
  banglaOpen?: boolean;
  /** Open About at its credits. */
  onShowCredits?: () => void;
}

export const ModelsSettings: React.FC<ModelsSettingsProps> = ({
  banglaOpen = false,
  onShowCredits = () => {},
}) => {
  const { t } = useTranslation();
  const loading = useModelStore((state) => state.loading);
  const [showEnglish, setShowEnglish] = useState(false);
  const [showBangla, setShowBangla] = useState(banglaOpen);

  return (
    <SettingsPage title={t("settings.models.title")}>
      <div className="flex flex-col gap-3">
        {/* Wait for the list, so English never flashes "Model missing". */}
        {!loading && (
          <EnglishSection
            open={showEnglish}
            onToggle={() => setShowEnglish(!showEnglish)}
          />
        )}
        <BanglaSection
          open={showBangla}
          onToggle={() => setShowBangla(!showBangla)}
          onShowCredits={onShowCredits}
        />
      </div>
    </SettingsPage>
  );
};
