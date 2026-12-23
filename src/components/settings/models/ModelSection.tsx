import React, { useId } from "react";
import { ChevronDown, TriangleAlert } from "lucide-react";

interface ModelSectionProps {
  title: string;
  /** What this language uses, shown while closed too. */
  using: string;
  status: string;
  /** Something is missing, so mark the status with a warning sign. */
  problem: boolean;
  footer: string;
  open: boolean;
  onToggle: () => void;
  children: React.ReactNode;
}

/** One language on the Models page. Closed, it still says whether it is ready. */
export const ModelSection: React.FC<ModelSectionProps> = ({
  title,
  using,
  status,
  problem,
  footer,
  open,
  onToggle,
  children,
}) => {
  const contentId = useId();
  return (
    <section className="overflow-hidden rounded-xl border border-border">
      <h2>
        <button
          type="button"
          aria-expanded={open}
          aria-controls={contentId}
          onClick={onToggle}
          className="flex w-full cursor-pointer items-center gap-3.5 bg-panel px-4.5 py-3.5 text-start -outline-offset-2"
        >
          <span className="min-w-0 flex-1">
            <span className="block text-[22px] font-bold leading-[30px]">
              {title}
            </span>
            <span className="block text-sm leading-5">{using}</span>
          </span>
          {problem && (
            <TriangleAlert
              aria-hidden="true"
              className="-me-1.5 h-[18px] w-[18px] shrink-0"
            />
          )}
          <span className="text-sm font-semibold leading-5">{status}</span>
          <ChevronDown
            aria-hidden="true"
            className={`h-[18px] w-[18px] shrink-0 transition-transform ${open ? "rotate-180" : ""}`}
          />
        </button>
      </h2>
      {open && (
        <div id={contentId} className="flex flex-col gap-6 px-4.5 pb-3.5 pt-4">
          {children}
          <p className="text-sm text-mid-gray">{footer}</p>
        </div>
      )}
    </section>
  );
};
