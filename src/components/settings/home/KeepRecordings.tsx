import React from "react";
import { useTranslation } from "react-i18next";
import { ask } from "@tauri-apps/plugin-dialog";
import type { RecordingRetentionPeriod } from "@/bindings";
import { useSettings } from "@/hooks/useSettings";
import { Dropdown } from "../../ui/Dropdown";
import { SettingContainer } from "../../ui/SettingContainer";

const LIMITS = [5, 50, 200];
/** From the shortest to the longest. */
const PERIODS = ["days3", "weeks2", "months3"];

/** Whether changing the choice can delete recordings that are kept now. */
export const mayDelete = (from: string, to: string): boolean => {
  if (to === "never") return false;
  if (Number(from) >= 0 && Number(to) >= 0) return Number(to) < Number(from);
  if (PERIODS.includes(from) && PERIODS.includes(to))
    return PERIODS.indexOf(to) < PERIODS.indexOf(from);
  return true;
};

/**
 * How many recordings to keep, or for how long. One choice for two saved
 * settings, because the number only counts while the period says so.
 */
export const KeepRecordings: React.FC<{ onChanged: () => void }> = ({
  onChanged,
}) => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const limit = getSetting("history_limit") ?? 5;
  const period = getSetting("recording_retention_period") ?? "never";
  const value = period === "preserve_limit" ? String(limit) : period;

  // A number chosen in an older version stays available while it is in use.
  const limits = [
    ...new Set(period === "preserve_limit" ? [...LIMITS, limit] : LIMITS),
  ].sort((a, b) => a - b);
  const options = [
    ...limits.map((count) => ({
      value: String(count),
      label: t("settings.home.keep.latest", { count }),
    })),
    ...[...PERIODS, "never"].map((id) => ({
      value: id,
      label: t(`settings.home.keep.${id}`),
    })),
  ];

  const choose = async (next: string) => {
    if (next === value) return;
    if (
      mayDelete(value, next) &&
      !(await ask(t("settings.home.keep.confirm"), {
        title: t("settings.home.keep.confirmTitle"),
        kind: "warning",
      }))
    ) {
      return;
    }
    if (Number(next) >= 0) {
      // The number first: each change deletes at once, by both settings.
      await updateSetting("history_limit", Number(next));
      if (period !== "preserve_limit")
        await updateSetting("recording_retention_period", "preserve_limit");
    } else {
      await updateSetting(
        "recording_retention_period",
        next as RecordingRetentionPeriod,
      );
    }
    onChanged();
  };

  return (
    <SettingContainer
      title={t("settings.home.keep.title")}
      description={t("settings.home.keep.description")}
    >
      <Dropdown
        options={options}
        selectedValue={value}
        onSelect={(next) => void choose(next)}
        disabled={
          isUpdating("history_limit") ||
          isUpdating("recording_retention_period")
        }
      />
    </SettingContainer>
  );
};
