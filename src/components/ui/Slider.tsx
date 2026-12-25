import React from "react";
import { useTranslation } from "react-i18next";
import { SettingContainer } from "./SettingContainer";
import { ResetButton } from "./ResetButton";

interface RangeProps {
  label: string;
  value: number;
  onChange: (value: number) => void;
  min: number;
  max: number;
  step?: number;
  disabled?: boolean;
}

/** Only the slider, for a row that has another control too. */
export const Range: React.FC<RangeProps> = ({
  label,
  value,
  onChange,
  min,
  max,
  step = 0.01,
  disabled = false,
}) => {
  const filled = ((value - min) / (max - min)) * 100;
  return (
    <input
      type="range"
      aria-label={label}
      min={min}
      max={max}
      step={step}
      value={value}
      onChange={(event) => onChange(parseFloat(event.target.value))}
      disabled={disabled}
      className="h-2 w-32 cursor-pointer appearance-none rounded-lg focus:outline-none focus:ring-2 focus:ring-logo-primary disabled:cursor-not-allowed disabled:opacity-50"
      style={{
        background: `linear-gradient(to right, var(--color-background-ui) ${filled}%, var(--color-field-border) ${filled}%)`,
      }}
    />
  );
};

interface SliderProps extends RangeProps {
  description: string;
  formatValue?: (value: number) => string;
  onReset: () => void;
  isResetting: boolean;
}

export const Slider: React.FC<SliderProps> = ({
  label,
  description,
  formatValue = (value) => value.toFixed(2),
  onReset,
  isResetting,
  ...range
}) => {
  const { t } = useTranslation();
  return (
    <SettingContainer title={label} description={description}>
      <div className="flex items-center gap-1">
        <Range label={label} {...range} />
        <span className="w-16 text-end text-sm font-semibold tabular-nums">
          {formatValue(range.value)}
        </span>
        <ResetButton
          onClick={onReset}
          disabled={isResetting}
          ariaLabel={t("common.resetLabel", { name: label })}
        />
      </div>
    </SettingContainer>
  );
};
