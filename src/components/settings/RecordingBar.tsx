import React from "react";
import { useTranslation } from "react-i18next";
import type { OverlayPosition, OverlayStyle } from "@/bindings";
import { useEnglish } from "../../hooks/useEnglish";
import { useOsType } from "../../hooks/useOsType";
import { useSettings } from "../../hooks/useSettings";
import { SegmentedControl } from "../ui/SegmentedControl";
import { SettingContainer } from "../ui/SettingContainer";

const STYLES: OverlayStyle[] = ["none", "minimal", "live"];
const POSITIONS: OverlayPosition[] = ["bottom", "top"];

const useBarStyle = (): OverlayStyle =>
  useSettings().getSetting("overlay_style") ?? "live";

/** How much the bar on the screen shows while recording. */
export const RecordingBar: React.FC = () => {
  const { t } = useTranslation();
  const osType = useOsType();
  const { updateSetting, isUpdating } = useSettings();
  const { online, activeModel } = useEnglish();
  const style = useBarStyle();

  // Live words need a model that can show them, so say when there is none.
  const canShowWords = !online && activeModel?.supports_streaming;
  const description =
    osType === "linux"
      ? "linux"
      : style === "live" && !canShowWords
        ? "needsModel"
        : "live";

  return (
    <SettingContainer
      title={t("settings.general.bar.title")}
      description={t(`settings.general.bar.description.${description}`)}
    >
      <SegmentedControl
        label={t("settings.general.bar.title")}
        value={style}
        options={STYLES.map((value) => ({
          value,
          label: t(`settings.general.bar.${value}`),
        }))}
        onChange={(value) =>
          void updateSetting("overlay_style", value as OverlayStyle)
        }
        disabled={isUpdating("overlay_style")}
      />
    </SettingContainer>
  );
};

/** Where the bar sits. Nothing to choose while it is off. */
export const RecordingBarPosition: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  if (useBarStyle() === "none") return null;

  return (
    <SettingContainer title={t("settings.general.barPosition.title")}>
      <SegmentedControl
        label={t("settings.general.barPosition.title")}
        // An old store can hold "none" here, which means the default.
        value={getSetting("overlay_position") === "top" ? "top" : "bottom"}
        options={POSITIONS.map((value) => ({
          value,
          label: t(`settings.general.barPosition.${value}`),
        }))}
        onChange={(value) =>
          void updateSetting("overlay_position", value as OverlayPosition)
        }
        disabled={isUpdating("overlay_position")}
      />
    </SettingContainer>
  );
};
