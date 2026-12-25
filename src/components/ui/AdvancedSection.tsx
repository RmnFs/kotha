import React, { useId, useState } from "react";
import { ChevronDown } from "lucide-react";
import { useTranslation } from "react-i18next";

/**
 * The closed part at the bottom of a page, for settings most people never
 * need. Every page that has one uses this, so they always look the same.
 */
export const AdvancedSection: React.FC<{ children: React.ReactNode }> = ({
  children,
}) => {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const contentId = useId();
  return (
    <section className="flex flex-col gap-6">
      <h2 className="self-start">
        <button
          type="button"
          aria-expanded={open}
          aria-controls={contentId}
          onClick={() => setOpen(!open)}
          className="-ms-1.5 flex min-h-9 cursor-pointer items-center gap-2 rounded-lg px-1.5 text-base font-semibold hover:bg-control"
        >
          <ChevronDown
            aria-hidden="true"
            className={`h-4 w-4 transition-transform ${open ? "" : "-rotate-90"}`}
          />
          {t("common.advanced")}
        </button>
      </h2>
      {open && (
        <div id={contentId} className="flex flex-col gap-6">
          {children}
        </div>
      )}
    </section>
  );
};
