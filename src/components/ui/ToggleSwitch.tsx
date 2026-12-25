import React from "react";
import { SettingContainer } from "./SettingContainer";

interface SwitchProps {
  label: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
}

/** Only the switch, for a row that has another control too. */
export const Switch: React.FC<SwitchProps> = ({
  label,
  checked,
  onChange,
  disabled = false,
}) => (
  <label
    className={`flex items-center ${disabled ? "cursor-not-allowed" : "cursor-pointer"}`}
  >
    <input
      type="checkbox"
      role="switch"
      aria-label={label}
      value=""
      className="sr-only peer"
      checked={checked}
      disabled={disabled}
      onChange={(e) => onChange(e.target.checked)}
    />
    <div className="relative w-11 h-6 bg-field-border peer-focus-visible:outline-2 peer-focus-visible:outline-offset-2 peer-focus-visible:outline-logo-primary rounded-full peer peer-checked:after:translate-x-full after:content-[''] after:absolute after:top-[2px] after:start-[2px] after:bg-white after:rounded-full after:h-5 after:w-5 after:transition-all peer-checked:bg-background-ui peer-disabled:opacity-50"></div>
  </label>
);

interface ToggleSwitchProps extends SwitchProps {
  isUpdating?: boolean;
  description?: string;
}

export const ToggleSwitch: React.FC<ToggleSwitchProps> = ({
  label,
  description,
  disabled = false,
  isUpdating = false,
  ...props
}) => (
  <SettingContainer title={label} description={description} disabled={disabled}>
    <Switch label={label} disabled={disabled || isUpdating} {...props} />
    {isUpdating && (
      <div className="absolute inset-0 flex items-center justify-center">
        <div className="w-4 h-4 border-2 border-logo-primary border-t-transparent rounded-full animate-spin"></div>
      </div>
    )}
  </SettingContainer>
);
