import React, { useEffect, useRef, useState } from "react";
import { Input } from "./Input";
import { useSettingRow } from "./settingsRows";

interface DraftInputProps
  extends Omit<
    React.InputHTMLAttributes<HTMLInputElement>,
    "value" | "onChange" | "onBlur"
  > {
  value: string;
  /** Called when the user leaves the field or presses Return, if it changed. */
  onSave: (value: string) => void | Promise<void>;
}

/**
 * A text field that saves when the user is done, not on every key press. Shows
 * the saved value again whenever that changes.
 */
export const DraftInput: React.FC<DraftInputProps> = ({
  value,
  onSave,
  className = "w-60",
  ...props
}) => {
  const row = useSettingRow();
  const [draft, setDraft] = useState(value);
  const savedValue = useRef(value);
  useEffect(() => {
    savedValue.current = value;
    setDraft(value);
  }, [value]);

  const save = async () => {
    if (draft === value) return;
    await onSave(draft);
    // If the new value was refused or cleaned up, show what is really saved,
    // unless the user is already typing something else.
    setDraft((current) => (current === draft ? savedValue.current : current));
  };

  return (
    <Input
      aria-label={row?.label}
      autoComplete="off"
      spellCheck={false}
      {...props}
      value={draft}
      onChange={(event) => setDraft(event.target.value)}
      onKeyDown={(event) => {
        if (event.key === "Enter") event.currentTarget.blur();
      }}
      onBlur={() => void save()}
      className={`min-h-9 max-w-full ${className}`}
    />
  );
};
