import React, { useEffect, useRef, useState } from "react";
import { Tooltip } from "./Tooltip";
import { SettingRowContext, useSettingsRows } from "./settingsRows";

type TooltipPosition = "top" | "bottom";

interface SettingContainerProps {
  title: string;
  description?: string;
  children?: React.ReactNode;
  descriptionMode?: "inline" | "tooltip";
  grouped?: boolean;
  layout?: "horizontal" | "stacked";
  disabled?: boolean;
  tooltipPosition?: "top" | "bottom";
}

export const SettingContainer: React.FC<SettingContainerProps> = ({
  title,
  description,
  children,
  descriptionMode = "tooltip",
  grouped = false,
  layout = "horizontal",
  disabled = false,
  tooltipPosition = "top",
}) => {
  const rows = useSettingsRows();
  const [menuSlot, setMenuSlot] = useState<HTMLElement | null>(null);
  const [isHovered, setIsHovered] = useState(false);
  const [isPinned, setIsPinned] = useState(false);
  const tooltipRef = useRef<HTMLDivElement>(null);
  const showTooltip = isHovered || isPinned;

  // Handle click outside to close tooltip
  useEffect(() => {
    const handleClickOutside = (event: MouseEvent) => {
      if (
        tooltipRef.current &&
        !tooltipRef.current.contains(event.target as Node)
      ) {
        setIsPinned(false);
      }
    };

    if (showTooltip) {
      document.addEventListener("mousedown", handleClickOutside);
      return () =>
        document.removeEventListener("mousedown", handleClickOutside);
    }
  }, [showTooltip]);

  const togglePinnedTooltip = () => {
    setIsPinned((pinned) => !pinned);
  };

  if (rows) {
    return (
      <SettingRowContext.Provider value={{ label: title, menuSlot }}>
        <div className="flex flex-wrap items-center justify-between gap-x-5 gap-y-2 border-b border-border py-3">
          <div
            className={`min-w-0 flex-[1_1_13rem] ${disabled ? "opacity-50" : ""}`}
          >
            <p className="text-base font-semibold leading-5">{title}</p>
            {description && (
              <p className="text-sm leading-[1.35] text-mid-gray">
                {description}
              </p>
            )}
          </div>
          <div className="relative flex min-w-0 max-w-full items-center">
            {children}
          </div>
          <div
            ref={setMenuSlot}
            className="order-last basis-full empty:hidden"
          />
        </div>
      </SettingRowContext.Provider>
    );
  }

  const infoButton = (position: TooltipPosition) => (
    <div ref={tooltipRef} className="relative">
      <button
        type="button"
        className="flex w-4 h-4 text-mid-gray cursor-help hover:text-logo-primary transition-colors duration-200 focus:outline-none focus-visible:text-logo-primary"
        aria-label="More information"
        aria-expanded={showTooltip}
        onMouseEnter={() => setIsHovered(true)}
        onMouseLeave={() => setIsHovered(false)}
        onFocus={() => setIsHovered(true)}
        onBlur={() => setIsHovered(false)}
        onClick={togglePinnedTooltip}
        onKeyDown={(event) => {
          if (event.key === "Escape") {
            setIsPinned(false);
            event.currentTarget.blur();
          }
        }}
      >
        <svg
          className="w-4 h-4 select-none"
          fill="none"
          stroke="currentColor"
          viewBox="0 0 24 24"
          aria-hidden="true"
        >
          <path
            strokeLinecap="round"
            strokeLinejoin="round"
            strokeWidth={2}
            d="M13 16h-1v-4h-1m1-4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z"
          />
        </svg>
      </button>
      {showTooltip && (
        <Tooltip targetRef={tooltipRef} position={position}>
          <p className="text-sm text-center leading-relaxed">{description}</p>
        </Tooltip>
      )}
    </div>
  );

  const containerClasses = grouped
    ? "px-4 py-3"
    : "px-4 py-3 rounded-xl border border-border bg-surface";

  if (layout === "stacked") {
    if (descriptionMode === "tooltip") {
      return (
        <div className={containerClasses}>
          <div className="flex items-center gap-2 mb-2">
            <h3
              className={`text-sm font-semibold ${disabled ? "opacity-50" : ""}`}
            >
              {title}
            </h3>
            {infoButton("top")}
          </div>
          <div className="w-full">{children}</div>
        </div>
      );
    }

    return (
      <div className={containerClasses}>
        <div className="mb-2">
          <h3
            className={`text-sm font-semibold ${disabled ? "opacity-50" : ""}`}
          >
            {title}
          </h3>
          <p
            className={`text-sm text-mid-gray ${disabled ? "opacity-50" : ""}`}
          >
            {description}
          </p>
        </div>
        <div className="w-full">{children}</div>
      </div>
    );
  }

  // Horizontal layout (default)
  const horizontalContainerClasses = grouped
    ? "flex items-center justify-between min-h-14 gap-4 px-4 py-3"
    : "flex items-center justify-between min-h-14 gap-4 px-4 py-3 rounded-xl border border-border bg-surface";

  if (descriptionMode === "tooltip") {
    return (
      <div className={horizontalContainerClasses}>
        <div className="max-w-2/3">
          <div className="flex items-center gap-2">
            <h3
              className={`text-sm font-semibold ${disabled ? "opacity-50" : ""}`}
            >
              {title}
            </h3>
            {infoButton(tooltipPosition)}
          </div>
        </div>
        <div className="relative">{children}</div>
      </div>
    );
  }

  return (
    <div className={horizontalContainerClasses}>
      <div className="max-w-2/3">
        <h3 className={`text-sm font-semibold ${disabled ? "opacity-50" : ""}`}>
          {title}
        </h3>
        <p className={`text-sm text-mid-gray ${disabled ? "opacity-50" : ""}`}>
          {description}
        </p>
      </div>
      <div className="relative">{children}</div>
    </div>
  );
};
