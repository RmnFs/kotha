import React from "react";
import { useTranslation } from "react-i18next";
import KothaMark from "./icons/KothaMark";
import { useSettings } from "../hooks/useSettings";
import {
  GeneralSettings,
  AdvancedSettings,
  HistorySettings,
  DebugSettings,
  AboutSettings,
  PostProcessingSettings,
  ModelsSettings,
} from "./settings";

export type SidebarSection = keyof typeof SECTIONS_CONFIG;

interface SectionConfig {
  labelKey: string;
  component: React.ComponentType;
  enabled: (settings: any) => boolean;
}

export const SECTIONS_CONFIG = {
  general: {
    labelKey: "sidebar.general",
    component: GeneralSettings,
    enabled: () => true,
  },
  history: {
    labelKey: "sidebar.history",
    component: HistorySettings,
    enabled: () => true,
  },
  models: {
    labelKey: "sidebar.models",
    component: ModelsSettings,
    enabled: () => true,
  },
  advanced: {
    labelKey: "sidebar.advanced",
    component: AdvancedSettings,
    enabled: () => true,
  },
  postprocessing: {
    labelKey: "sidebar.postProcessing",
    component: PostProcessingSettings,
    enabled: (settings) => settings?.post_process_enabled ?? false,
  },
  debug: {
    labelKey: "sidebar.debug",
    component: DebugSettings,
    enabled: (settings) => settings?.debug_mode ?? false,
  },
  about: {
    labelKey: "sidebar.about",
    component: AboutSettings,
    enabled: () => true,
  },
} as const satisfies Record<string, SectionConfig>;

interface SidebarProps {
  activeSection: SidebarSection;
  onSectionChange: (section: SidebarSection) => void;
}

export const Sidebar: React.FC<SidebarProps> = ({
  activeSection,
  onSectionChange,
}) => {
  const { t } = useTranslation();
  const { settings } = useSettings();

  const availableSections = Object.entries(SECTIONS_CONFIG)
    .filter(([_, config]) => config.enabled(settings))
    .map(([id, config]) => ({ id: id as SidebarSection, ...config }));

  return (
    <aside className="flex h-full w-44 shrink-0 flex-col gap-5 overflow-y-auto bg-sidebar px-3 py-5 text-white">
      <div className="flex items-center gap-2 px-2">
        <KothaMark size={32} onDark />
        {/* eslint-disable-next-line i18next/no-literal-string */}
        <span className="text-[22px] font-bold leading-7">Kotha</span>
      </div>
      <nav aria-label={t("sidebar.label")} className="flex flex-col gap-0.5">
        {availableSections.map((section) => {
          const isActive = activeSection === section.id;
          return (
            <button
              type="button"
              key={section.id}
              className={`min-h-9 cursor-pointer rounded-lg px-3 py-1 text-start text-base font-semibold transition-colors focus-visible:outline-white ${
                isActive ? "bg-white text-brand" : "hover:bg-white/12"
              }`}
              onClick={() => onSectionChange(section.id)}
              aria-current={isActive ? "page" : undefined}
            >
              {t(section.labelKey)}
            </button>
          );
        })}
      </nav>
    </aside>
  );
};
