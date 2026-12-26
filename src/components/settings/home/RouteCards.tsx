import React from "react";
import { useTranslation } from "react-i18next";
import { useBangla } from "@/hooks/useBangla";
import { useDeviceName } from "@/hooks/useDeviceName";
import { useEnglish } from "@/hooks/useEnglish";
import { useOsType } from "@/hooks/useOsType";
import { useSettings } from "@/hooks/useSettings";
import { formatKeycaps, getKeycaps } from "@/lib/utils/keyboard";
import { useModelStore } from "@/stores/modelStore";
import type { Page } from "../../Sidebar";

interface RouteCardProps {
  name: string;
  /** Keys to show when fn taps are off. */
  shortcut: string;
  /** How many fn taps start this language, or null when fn taps are off. */
  taps: 2 | 3 | null;
  hold: boolean;
  note: string;
  /** Nothing can be recorded until something is done on the language's page. */
  needsSetup: boolean;
  onOpenShortcuts: () => void;
  onOpenLanguage: () => void;
  className: string;
}

const RouteCard: React.FC<RouteCardProps> = ({
  name,
  shortcut,
  taps,
  hold,
  note,
  needsSetup,
  onOpenShortcuts,
  onOpenLanguage,
  className,
}) => {
  const { t } = useTranslation();
  const osType = useOsType();
  const shortcutKeys = getKeycaps(shortcut, osType);
  const keys = taps ? Array<string>(taps).fill("fn") : shortcutKeys;
  const action = taps
    ? t(`settings.home.cards.taps.${taps}`)
    : t(`settings.home.cards.${hold ? "hold" : "press"}`);
  const link = t(`settings.home.cards.${needsSetup ? "setUp" : "settings"}`);
  const alternative =
    taps && shortcutKeys.length > 0
      ? `${t(`settings.home.cards.${hold ? "orHold" : "orPress"}`, {
          keys: formatKeycaps(shortcut, osType),
        })} `
      : "";

  return (
    <section
      className={`flex flex-[1_1_15rem] flex-col gap-3 rounded-xl px-4.5 py-4 ${className}`}
    >
      <h2 className="text-2xl font-bold leading-8">{name}</h2>
      <button
        type="button"
        title={t("settings.home.cards.changeKeys")}
        onClick={onOpenShortcuts}
        className="group flex cursor-pointer flex-wrap items-center gap-1.5 self-start rounded-lg text-start focus-visible:outline-current"
      >
        {keys.map((key, index) => (
          <kbd
            key={index}
            className="flex h-9 min-w-9 items-center justify-center rounded-lg bg-white px-2.5 font-[inherit] text-base font-semibold text-[#0f2c22]"
          >
            {key}
          </kbd>
        ))}
        <span className="ps-1.5 text-base font-semibold leading-5 underline-offset-2 group-hover:underline">
          {action}
        </span>
      </button>
      <div className="mt-auto flex items-end justify-between gap-4 text-sm leading-5">
        <p>
          {alternative}
          {note}
        </p>
        <button
          type="button"
          aria-label={`${name}: ${link}`}
          onClick={onOpenLanguage}
          className="shrink-0 cursor-pointer rounded font-semibold underline underline-offset-2 focus-visible:outline-current"
        >
          {link}
        </button>
      </div>
    </section>
  );
};

interface RouteCardsProps {
  onOpen: (page: Page) => void;
}

/** Shows how to start each language, and whether it is ready. */
export const RouteCards: React.FC<RouteCardsProps> = ({ onOpen }) => {
  const { t } = useTranslation();
  const osType = useOsType();
  const device = useDeviceName();
  const { getSetting } = useSettings();
  const loading = useModelStore((state) => state.loading);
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

  const banglaNote = {
    notSetUp: t("settings.home.cards.notSetUp"),
    missing: t("settings.home.cards.missing"),
    downloading: t("settings.home.cards.downloading", {
      percentage: bangla.downloadPercentage,
    }),
    sttKeyMissing: t("settings.home.cards.keyMissing", {
      service: bangla.sttService,
    }),
    // These two still type something, so the card says where Bangla runs.
    chooseService: null,
    llmKeyMissing: null,
    ready: null,
  }[bangla.problem ?? "ready"];
  const englishNote = {
    notSetUp: t("settings.home.cards.notSetUp"),
    missing: t("settings.home.cards.missing"),
    downloading: t("settings.home.cards.downloading", {
      percentage: english.downloadPercentage,
    }),
    keyMissing: t("settings.home.cards.keyMissing", {
      service: english.serviceName,
    }),
    ready: null,
  }[english.problem ?? "ready"];
  const runs = (online: boolean) =>
    t(`settings.home.cards.${online ? "online" : "onDevice"}`, { device });

  return (
    <div className="flex flex-wrap gap-3">
      <RouteCard
        name="বাংলা"
        shortcut={bindings.transcribe_bangla_romanized?.current_binding ?? ""}
        taps={taps("bangla_and_local")}
        hold={hold}
        note={loading ? "" : (banglaNote ?? runs(!bangla.onDevice))}
        needsSetup={
          !loading &&
          ["notSetUp", "missing", "sttKeyMissing"].includes(
            bangla.problem ?? "",
          )
        }
        onOpenShortcuts={() => onOpen("shortcuts")}
        onOpenLanguage={() => onOpen("bangla")}
        className="bg-brand text-white"
      />
      <RouteCard
        name={t("sidebar.english")}
        shortcut={bindings.transcribe?.current_binding ?? ""}
        taps={taps("local_and_bangla")}
        hold={hold}
        note={englishNote ?? runs(english.online)}
        needsSetup={["notSetUp", "missing", "keyMissing"].includes(
          english.problem ?? "",
        )}
        onOpenShortcuts={() => onOpen("shortcuts")}
        onOpenLanguage={() => onOpen("english")}
        className="bg-panel"
      />
    </div>
  );
};
