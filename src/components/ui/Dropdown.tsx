import React, { useEffect, useRef, useState } from "react";
import { ChevronDown } from "lucide-react";
import { createPortal } from "react-dom";
import { useTranslation } from "react-i18next";
import { Input } from "./Input";
import { SegmentedControl } from "./SegmentedControl";
import { useSettingRow } from "./settingRow";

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
   * Show up to three options side by side instead of in a menu. Leave it off
   * when the options are device names or a changing list.
   */
  segmented?: boolean;
  /** Add a search field when the list is long. */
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

  if (segmented && options.length <= 3) {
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
};
