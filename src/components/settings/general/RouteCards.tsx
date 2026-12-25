import React from "react";
import { useTranslation } from "react-i18next";
import { MAX_ENGLISH_MINUTES } from "../../../bindings";
import { useBangla } from "../../../hooks/useBangla";
import { useEnglish } from "../../../hooks/useEnglish";
import { useOsType } from "../../../hooks/useOsType";
import { useSettings } from "../../../hooks/useSettings";
import { formatKeycaps, getKeycaps } from "../../../lib/utils/keyboard";
import {
  useEnglishDownloadId,
  useModelStore,
} from "../../../stores/modelStore";

interface RouteCardProps {
  name: string;
  /** Keys to show when fn taps are off. */
  shortcut: string;
  /** How many fn taps start this language, or null when fn taps are off. */
  taps: 2 | 3 | null;
  hold: boolean;
  note: string;
  className: string;
}

const RouteCard: React.FC<RouteCardProps> = ({
  name,
  shortcut,
  taps,
  hold,
  note,
  className,
}) => {
  const { t } = useTranslation();
  const osType = useOsType();
  const shortcutKeys = getKeycaps(shortcut, osType);
  const keys = taps ? Array<string>(taps).fill("fn") : shortcutKeys;
  const action = taps
    ? t(`settings.general.cards.taps.${taps}`)
    : t(`settings.general.cards.${hold ? "hold" : "press"}`);
  const alternative =
    taps && shortcutKeys.length > 0
      ? `${t(`settings.general.cards.${hold ? "orHold" : "orPress"}`, {
          keys: formatKeycaps(shortcut, osType),
        })} `
      : "";

  return (
    <section
      className={`flex flex-[1_1_15rem] flex-col gap-3 rounded-xl px-4.5 py-4 ${className}`}
    >
      <h2 className="text-2xl font-bold leading-8">{name}</h2>
      <div className="flex flex-wrap items-center gap-1.5">
        {keys.map((key, index) => (
          <kbd
            key={index}
            className="flex h-9 min-w-9 items-center justify-center rounded-lg bg-white px-2.5 font-[inherit] text-base font-semibold text-[#0f2c22]"
          >
            {key}
          </kbd>
        ))}
        <span className="ps-1.5 text-base font-semibold leading-5">
          {action}
        </span>
      </div>
      <p className="text-sm leading-5">
        {alternative}
        {note}
      </p>
    </section>
  );
};

/** Shows how to start each language, following the settings below it. */
export const RouteCards: React.FC = () => {
  const { t } = useTranslation();
  const osType = useOsType();
  const { getSetting } = useSettings();
  const { currentModel, downloadProgress, loading } = useModelStore();
  const bangla = useBangla();
  const english = useEnglish();

  const bindings = getSetting("bindings") ?? {};
  const hold = getSetting("push_to_talk") ?? false;
  const order =
    osType === "macos" && getSetting("keyboard_implementation") === "handy_keys"
      ? (getSetting("double_tap_fn") ?? "off")
      : "off";
  const taps = (first: typeof order) =>
    order === "off" ? null : order === first ? 2 : 3;

  // A new user lands here while the first model is still downloading.
  const downloadingId = useEnglishDownloadId();
  const minutes = MAX_ENGLISH_MINUTES;
  const englishNote = english.online
    ? t("settings.general.cards.englishOnline", { minutes })
    : loading || currentModel
      ? t("settings.general.cards.english", { minutes })
      : downloadingId
        ? t("settings.general.cards.englishDownloading", {
            percentage: Math.round(
              downloadProgress[downloadingId]?.percentage ?? 0,
            ),
          })
        : t("settings.general.cards.englishNoModel");

  const banglaNote =
    bangla.problem === "notSetUp" ||
    bangla.problem === "missing" ||
    bangla.problem === "downloading"
      ? bangla.problem
      : !bangla.onDevice
        ? "online"
        : bangla.usesLetterService
          ? "onDeviceThenService"
          : "onDevice";

  return (
    <div className="flex flex-wrap gap-3">
      <RouteCard
        name="বাংলা"
        shortcut={bindings.transcribe_bangla_romanized?.current_binding ?? ""}
        taps={taps("bangla_and_local")}
        hold={hold}
        note={
          loading
            ? ""
            : t(`settings.general.cards.bangla.${banglaNote}`, {
                percentage: bangla.downloadPercentage,
              })
        }
        className="bg-brand text-white"
      />
      <RouteCard
        name={t("settings.general.languages.english")}
        shortcut={bindings.transcribe?.current_binding ?? ""}
        taps={taps("local_and_bangla")}
        hold={hold}
        note={englishNote}
        className="bg-panel"
      />
    </div>
  );
};
