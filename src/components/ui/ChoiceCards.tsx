import React from "react";
import { Check } from "lucide-react";

export interface Choice {
  value: string;
  label: string;
  text: string;
  /** Smaller line at the bottom, such as the download size. */
  note?: string;
}

interface ChoiceCardsProps {
  label: string;
  options: Choice[];
  value: string | null;
  onChange: (value: string) => void;
  disabled?: boolean;
}

/** Two or three big choices side by side, for the main question of a page. */
export const ChoiceCards: React.FC<ChoiceCardsProps> = ({
  label,
  options,
  value,
  onChange,
  disabled = false,
}) => (
  <div role="group" aria-label={label} className="flex flex-wrap gap-3 pt-2">
    {options.map((option) => {
      const selected = option.value === value;
      return (
        <button
          key={option.value}
          type="button"
          aria-pressed={selected}
          disabled={disabled}
          onClick={() => !selected && onChange(option.value)}
          className={`flex flex-[1_1_11rem] flex-col items-start rounded-xl border-2 px-4 py-3 text-start transition-colors disabled:cursor-not-allowed disabled:opacity-60 ${
            selected
              ? "border-logo-primary bg-panel"
              : "cursor-pointer border-border hover:border-logo-primary"
          }`}
        >
          <span className="flex items-center gap-2.5 text-[17px] font-bold leading-6">
            <span
              aria-hidden="true"
              className={`flex h-[18px] w-[18px] shrink-0 items-center justify-center rounded-full border-2 ${
                selected
                  ? "border-background-ui bg-background-ui text-white"
                  : "border-field-border"
              }`}
            >
              {selected && <Check className="h-3 w-3" strokeWidth={3.5} />}
            </span>
            {option.label}
          </span>
          <span className="pt-1 text-sm leading-5">{option.text}</span>
          {option.note && (
            <span className="mt-auto pt-1 text-sm leading-5 text-mid-gray">
              {option.note}
            </span>
          )}
        </button>
      );
    })}
  </div>
);
