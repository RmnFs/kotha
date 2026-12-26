import React from "react";
import { CircleArrowUp, TriangleAlert } from "lucide-react";
import { useTranslation } from "react-i18next";
import { useBangla } from "../hooks/useBangla";
import { useEnglish } from "../hooks/useEnglish";
import { useSettings } from "../hooks/useSettings";
import { useUpdateStore } from "../stores/updateStore";
import KothaMark from "./icons/KothaMark";

/** The pages, in the groups the sidebar shows them in. */
const PAGE_GROUPS = [
  ["home"],
  ["bangla", "english"],
  ["shortcuts", "general", "about", "debug"],
] as const;

export type Page = (typeof PAGE_GROUPS)[number][number];

export const isPage = (name: string): name is Page =>
  PAGE_GROUPS.some((pages) => (pages as readonly string[]).includes(name));

interface SidebarProps {
  page: Page;
  onOpen: (page: Page) => void;
}

export const Sidebar: React.FC<SidebarProps> = ({ page, onOpen }) => {
  const { t } = useTranslation();
  const { getSetting } = useSettings();
  const { problem: banglaProblem } = useBangla();
  const { problem: englishProblem } = useEnglish();
  const newVersion = useUpdateStore((state) => state.update?.version);

  // A download that is running or a language nobody asked for needs no warning.
  const warnings: Partial<Record<Page, boolean>> = {
    bangla:
      banglaProblem !== null &&
      banglaProblem !== "downloading" &&
      banglaProblem !== "notSetUp",
    english:
      englishProblem !== null &&
      englishProblem !== "downloading" &&
      englishProblem !== "notSetUp",
  };

  return (
    <aside className="flex h-full w-44 shrink-0 flex-col gap-5 overflow-y-auto bg-sidebar px-3 py-5 text-white">
      <div className="flex items-center gap-2 px-2">
        <KothaMark size={32} onDark />
        {/* eslint-disable-next-line i18next/no-literal-string */}
        <span className="text-[22px] font-bold leading-7">Kotha</span>
      </div>
      <nav aria-label={t("sidebar.label")} className="flex flex-col gap-3">
        {PAGE_GROUPS.map((pages) => (
          <div key={pages[0]} className="flex flex-col gap-0.5">
            {pages
              .filter((id) => id !== "debug" || getSetting("debug_mode"))
              .map((id) => (
                <button
                  type="button"
                  key={id}
                  className={`flex min-h-9 cursor-pointer items-center justify-between gap-2 rounded-lg px-3 py-1 text-start text-base font-semibold transition-colors focus-visible:outline-white ${
                    page === id ? "bg-white text-brand" : "hover:bg-white/12"
                  }`}
                  onClick={() => onOpen(id)}
                  aria-current={page === id ? "page" : undefined}
                >
                  {t(`sidebar.${id}`)}
                  {warnings[id] && (
                    <TriangleAlert
                      role="img"
                      aria-label={t("sidebar.needsAttention")}
                      className="h-4 w-4 shrink-0"
                    />
                  )}
                </button>
              ))}
          </div>
        ))}
      </nav>
      {newVersion && (
        <button
          type="button"
          className="mt-auto flex cursor-pointer items-center gap-2 rounded-lg px-3 py-2 text-start text-sm font-semibold transition-colors hover:bg-white/12 focus-visible:outline-white"
          onClick={() => onOpen("about")}
        >
          <CircleArrowUp aria-hidden className="h-4 w-4 shrink-0" />
          {t("sidebar.updateAvailable")}
        </button>
      )}
    </aside>
  );
};
