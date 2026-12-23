import React from "react";

export interface Segment {
  value: string;
  label: string;
  disabled?: boolean;
}

interface SegmentedControlProps {
  label?: string;
  options: Segment[];
  value: string | null;
  onChange: (value: string) => void;
  disabled?: boolean;
}

/** Shows every option side by side. For two or three short options. */
export const SegmentedControl: React.FC<SegmentedControlProps> = ({
  label,
  options,
  value,
  onChange,
  disabled = false,
}) => (
  <div
    role="group"
    aria-label={label}
    className="flex flex-wrap gap-0.5 rounded-[10px] bg-control p-[3px]"
  >
    {options.map((option) => {
      const selected = option.value === value;
      return (
        <button
          key={option.value}
          type="button"
          aria-pressed={selected}
          disabled={disabled || option.disabled}
          onClick={() => !selected && onChange(option.value)}
          className={`min-h-8 rounded-[7px] px-3.5 py-0.5 text-sm font-semibold transition-colors disabled:cursor-not-allowed disabled:opacity-50 ${
            selected
              ? "bg-background-ui text-white"
              : "cursor-pointer text-text hover:bg-logo-primary/15"
          }`}
        >
          {option.label}
        </button>
      );
    })}
  </div>
);
