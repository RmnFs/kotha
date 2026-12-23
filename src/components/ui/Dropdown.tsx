import React, { useEffect, useRef, useState } from "react";
import { ChevronDown } from "lucide-react";
import { createPortal } from "react-dom";
import { useTranslation } from "react-i18next";
import { Input } from "./Input";
import { SegmentedControl } from "./SegmentedControl";
import { useSettingRow } from "./settingsRows";

export interface DropdownOption {
  value: string;
  label: string;
  disabled?: boolean;
}

interface DropdownProps {
  options: DropdownOption[];
  className?: string;
  selectedValue: string | null;
  onSelect: (value: string) => void;
  placeholder?: string;
  disabled?: boolean;
  onRefresh?: () => void;
  /**
   * In the row layout, show up to three options side by side instead of in a
   * menu. Leave it off when the options are device names or a changing list.
   */
  segmented?: boolean;
  /** In the row layout, add a search field when the list is long. */
  searchable?: boolean;
}

const SEARCH_THRESHOLD = 12;

export const Dropdown: React.FC<DropdownProps> = ({
  options,
  selectedValue,
  onSelect,
  className = "",
  placeholder = "Select an option...",
  disabled = false,
  onRefresh,
  segmented = false,
  searchable = false,
}) => {
  const { t } = useTranslation();
  const [isOpen, setIsOpen] = useState(false);
  const [query, setQuery] = useState("");
  const dropdownRef = useRef<HTMLDivElement>(null);
  const menuRef = useRef<HTMLDivElement>(null);
  const row = useSettingRow();

  useEffect(() => {
    const handleClickOutside = (event: MouseEvent) => {
      if (
        dropdownRef.current &&
        !dropdownRef.current.contains(event.target as Node) &&
        !menuRef.current?.contains(event.target as Node)
      ) {
        setIsOpen(false);
      }
    };
    document.addEventListener("mousedown", handleClickOutside);
    return () => document.removeEventListener("mousedown", handleClickOutside);
  }, []);

  const selectedOption = options.find(
    (option) => option.value === selectedValue,
  );

  const handleSelect = (value: string) => {
    onSelect(value);
    setIsOpen(false);
  };

  const handleToggle = () => {
    if (disabled) return;
    if (!isOpen && onRefresh) onRefresh();
    setQuery("");
    setIsOpen(!isOpen);
  };

  if (row && segmented && options.length <= 3) {
    return (
      <SegmentedControl
        label={row.label}
        options={options}
        value={selectedValue}
        onChange={onSelect}
        disabled={disabled}
      />
    );
  }

  if (row) {
    const currentLabel = selectedOption?.label || placeholder;
    const showSearch = searchable && options.length > SEARCH_THRESHOLD;
    const visibleOptions = options.filter((option) =>
      option.label.toLowerCase().includes(query.trim().toLowerCase()),
    );
    const closeOnEscape = (event: React.KeyboardEvent) => {
      if (event.key === "Escape") setIsOpen(false);
    };
    return (
      <div
        className={`min-w-0 ${className}`}
        ref={dropdownRef}
        onKeyDown={closeOnEscape}
      >
        <button
          type="button"
          aria-expanded={isOpen}
          aria-label={`${row.label}: ${currentLabel}`}
          className="flex min-h-9 max-w-64 cursor-pointer items-center gap-2.5 rounded-lg bg-control px-3.5 py-1 text-sm font-semibold transition-colors hover:bg-logo-primary/25 disabled:cursor-not-allowed disabled:opacity-50"
          onClick={handleToggle}
          disabled={disabled}
        >
          <span className="truncate">{currentLabel}</span>
          <ChevronDown
            aria-hidden="true"
            className={`h-4 w-4 shrink-0 transition-transform ${isOpen ? "rotate-180" : ""}`}
          />
        </button>
        {isOpen &&
          !disabled &&
          row.menuSlot &&
          createPortal(
            <div
              ref={menuRef}
              role="group"
              aria-label={row.label}
              onKeyDown={closeOnEscape}
              className="flex flex-wrap gap-1.5"
            >
              {showSearch && (
                <Input
                  autoFocus
                  value={query}
                  onChange={(event) => setQuery(event.target.value)}
                  onKeyDown={(event) => {
                    if (event.key === "Enter" && visibleOptions.length > 0) {
                      handleSelect(visibleOptions[0].value);
                    }
                  }}
                  placeholder={t("common.search")}
                  aria-label={t("common.search")}
                  className="min-h-9 basis-full"
                />
              )}
              {visibleOptions.length === 0 && (
                <p className="text-sm text-mid-gray">
                  {t("common.noOptionsFound")}
                </p>
              )}
              {visibleOptions.map((option) => (
                <button
                  key={option.value}
                  type="button"
                  aria-pressed={option.value === selectedValue}
                  disabled={option.disabled}
                  onClick={() => handleSelect(option.value)}
                  className={`min-h-9 rounded-lg px-3.5 py-1 text-start text-sm font-semibold transition-colors disabled:cursor-not-allowed disabled:opacity-50 ${
                    option.value === selectedValue
                      ? "bg-background-ui text-white"
                      : "cursor-pointer bg-control hover:bg-logo-primary/25"
                  }`}
                >
                  {option.label}
                </button>
              ))}
            </div>,
            row.menuSlot,
          )}
      </div>
    );
  }

  return (
    <div className={`relative ${className}`} ref={dropdownRef}>
      <button
        type="button"
        className={`px-3 py-2 text-sm font-semibold bg-surface-raised border border-field-border rounded-lg min-w-[200px] w-full text-start grid grid-cols-[1fr_auto] gap-2 items-center transition-[background-color,border-color,box-shadow] duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-logo-primary/20 ${
          disabled
            ? "opacity-50 cursor-not-allowed"
            : "cursor-pointer hover:border-logo-primary focus-visible:border-logo-primary"
        }`}
        onClick={handleToggle}
        disabled={disabled}
      >
        <span className="truncate">{selectedOption?.label || placeholder}</span>
        <svg
          className={`w-4 h-4 transition-transform duration-200 ${isOpen ? "transform rotate-180" : ""}`}
          fill="none"
          stroke="currentColor"
          viewBox="0 0 24 24"
        >
          <path
            strokeLinecap="round"
            strokeLinejoin="round"
            strokeWidth={2}
            d="M19 9l-7 7-7-7"
          />
        </svg>
      </button>
      {isOpen && !disabled && (
        <div className="absolute top-full left-0 right-0 mt-1 bg-surface-raised border border-border rounded-xl z-50 max-h-60 overflow-y-auto">
          {options.length === 0 ? (
            <div className="px-2 py-1 text-sm text-mid-gray">
              {t("common.noOptionsFound")}
            </div>
          ) : (
            options.map((option) => (
              <button
                key={option.value}
                type="button"
                className={`w-full px-3 py-2 text-sm text-start hover:bg-control transition-colors duration-150 ${
                  selectedValue === option.value
                    ? "bg-background-ui text-white font-semibold"
                    : ""
                } ${option.disabled ? "opacity-50 cursor-not-allowed" : ""}`}
                onClick={() => handleSelect(option.value)}
                disabled={option.disabled}
              >
                <span className="whitespace-normal break-words">
                  {option.label}
                </span>
              </button>
            ))
          )}
        </div>
      )}
    </div>
  );
};
