import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type KeyboardDiagnosticReport } from "@/bindings";
import { useOsType } from "../../../hooks/useOsType";
import { Button } from "../../ui/Button";
import { SettingContainer } from "../../ui/SettingContainer";

/**
 * Count-only keyboard capture test (macOS).
 *
 * Opens a short-lived listener and tallies how many key-down / key-up /
 * modifier / mouse events reach Kotha — never *which* keys were pressed.
 * The signature of stuck Secure Input (issue #1578) is modifier events
 * flowing while key-down stays at zero.
 */
export const KeyboardDiagnostic: React.FC = () => {
  const { t } = useTranslation();
  const osType = useOsType();
  const [running, setRunning] = useState(false);
  const [report, setReport] = useState<KeyboardDiagnosticReport | null>(null);
  const [error, setError] = useState<string | null>(null);

  if (osType !== "macos") {
    return null;
  }

  const runDiagnostic = async () => {
    setRunning(true);
    setReport(null);
    setError(null);
    try {
      const result = await commands.runKeyboardDiagnostic(10);
      if (result.status === "ok") {
        setReport(result.data);
      } else {
        setError(result.error);
      }
    } catch (e) {
      setError(String(e));
    } finally {
      setRunning(false);
    }
  };

  const verdict = (r: KeyboardDiagnosticReport): string => {
    if (r.secure_input_enabled && r.key_down === 0) {
      return t("settings.debug.keyboardDiagnostic.verdictBlocked");
    }
    if (!r.secure_input_enabled && r.key_down === 0 && r.flags_changed > 0) {
      return t("settings.debug.keyboardDiagnostic.verdictSuspicious");
    }
    if (r.key_down === 0 && r.flags_changed === 0 && r.mouse === 0) {
      return t("settings.debug.keyboardDiagnostic.verdictNoEvents");
    }
    return t("settings.debug.keyboardDiagnostic.verdictOk");
  };

  const secureInputLine = (r: KeyboardDiagnosticReport): string => {
    const state = r.secure_input_enabled
      ? t("settings.debug.keyboardDiagnostic.enabled")
      : t("settings.debug.keyboardDiagnostic.disabled");
    if (!r.secure_input_enabled) {
      return state;
    }
    const holder =
      r.culprit_name !== null
        ? t("settings.debug.keyboardDiagnostic.holder", {
            name: r.culprit_name,
            pid: r.culprit_pid,
          })
        : t("settings.debug.keyboardDiagnostic.holderUnknown");
    return `${state}, ${holder}`;
  };

  return (
    <>
      <SettingContainer
        title={t("settings.debug.keyboardDiagnostic.title")}
        description={
          running
            ? t("settings.debug.keyboardDiagnostic.running")
            : t("settings.debug.keyboardDiagnostic.description")
        }
      >
        <Button
          variant="secondary"
          size="row"
          className="min-w-22"
          onClick={() => void runDiagnostic()}
          disabled={running}
        >
          {t("settings.debug.keyboardDiagnostic.run")}
        </Button>
      </SettingContainer>
      {error !== null && (
        <p className="border-b border-border py-3 text-sm font-semibold text-error">
          {t("settings.debug.keyboardDiagnostic.failed", { error })}
        </p>
      )}
      {report !== null && (
        <div className="flex flex-col gap-1 border-b border-border py-3 text-sm">
          <p className="font-semibold">{verdict(report)}</p>
          <p>
            {t("settings.debug.keyboardDiagnostic.secureInputLabel")}:{" "}
            {secureInputLine(report)}
          </p>
          <p>
            {t("settings.debug.keyboardDiagnostic.counts", {
              down: report.key_down,
              up: report.key_up,
              modifiers: report.flags_changed,
              mouse: report.mouse,
            })}
          </p>
        </div>
      )}
    </>
  );
};
