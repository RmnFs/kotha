import React, { useRef } from "react";
import { useTranslation } from "react-i18next";
import { useOsType } from "../../hooks/useOsType";
import { formatKeycaps, formatKeyCombination } from "../../lib/utils/keyboard";
import { Button } from "../ui/Button";
import { ResetButton } from "../ui/ResetButton";
import { useSettingRow } from "../ui/settingsRows";

interface ShortcutKeysProps {
  binding: string;
  defaultBinding: string;
  /** Text shown while new keys are being pressed, or null when not recording. */
  recordingText: string | null;
  recordingRef: (element: HTMLElement | null) => void;
  onRecord: () => void;
  onReset: () => void;
  resetDisabled: boolean;
}

/** The current keys of a shortcut, a way to change them, and a reset. */
export const ShortcutKeys: React.FC<ShortcutKeysProps> = ({
  binding,
  defaultBinding,
  recordingText,
  recordingRef,
  onRecord,
  onReset,
  resetDisabled,
}) => {
  const { t } = useTranslation();
  const osType = useOsType();
  const row = useSettingRow();
  const recording = recordingText !== null;
  const pressedToRecord = useRef(false);

  // Start on release, not on press, so the Return or Space that opens the
  // recorder is never taken as the new shortcut. Keys pressed while recording
  // must not click the button either.
  const handleKey = (event: React.KeyboardEvent) => {
    if (event.key !== "Enter" && event.key !== " ") return;
    event.preventDefault();
    if (event.type === "keydown") {
      pressedToRecord.current = !recording;
    } else if (pressedToRecord.current) {
      pressedToRecord.current = false;
      onRecord();
    }
  };

  if (row) {
    const keys = formatKeycaps(binding, osType);
    return (
      <div className="flex items-center gap-1">
        {!recording && binding !== defaultBinding && (
          <Button
            variant="ghost"
            size="row"
            onClick={onReset}
            disabled={resetDisabled}
            aria-label={t("settings.general.shortcut.resetLabel", {
              name: row.label,
            })}
          >
            {t("settings.general.shortcut.reset")}
          </Button>
        )}
        <button
          type="button"
          ref={recordingRef}
          onClick={onRecord}
          onKeyDown={handleKey}
          onKeyUp={handleKey}
          aria-label={
            recording
              ? undefined
              : t("settings.general.shortcut.changeLabel", {
                  name: row.label,
                  keys,
                })
          }
          className={`min-h-9 min-w-24 cursor-pointer rounded-lg border bg-control px-3.5 py-1 text-base font-semibold transition-colors ${
            recording
              ? "border-text"
              : "border-transparent hover:bg-logo-primary/25"
          }`}
        >
          {recordingText ?? keys}
        </button>
      </div>
    );
  }

  return (
    <div className="flex items-center space-x-1">
      {recording ? (
        <div
          ref={recordingRef}
          className="px-2 py-1 text-sm font-semibold border border-logo-primary bg-logo-primary/30 rounded-md"
        >
          {recordingText}
        </div>
      ) : (
        <div
          className="px-2 py-1 text-sm font-semibold bg-mid-gray/10 border border-mid-gray/80 hover:bg-logo-primary/10 rounded-md cursor-pointer hover:border-logo-primary"
          onClick={onRecord}
        >
          {formatKeyCombination(binding, osType)}
        </div>
      )}
      <ResetButton onClick={onReset} disabled={resetDisabled} />
    </div>
  );
};
