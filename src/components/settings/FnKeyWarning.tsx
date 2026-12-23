import React from "react";
import { useTranslation } from "react-i18next";
import {
  useFnKeyAction,
  useOpenKeyboardSettings,
} from "../../hooks/useFnKeyAction";
import { Button } from "../ui/Button";

/**
 * Warns that macOS also acts on the Fn key, which Kotha cannot prevent. Render
 * only while double-tap Fn is on. Rechecks when the window regains focus, so
 * the warning disappears after the user fixes it in System Settings.
 */
export const FnKeyWarning: React.FC = () => {
  const { t } = useTranslation();
  const action = useFnKeyAction();
  const openSettings = useOpenKeyboardSettings();

  if (action === null || action === "do_nothing") return null;

  return (
    <div
      role="status"
      className="flex flex-wrap items-center gap-x-4 gap-y-3 rounded-xl bg-warning-panel px-4 py-3 text-warning-ink"
    >
      <div className="min-w-60 flex-1 text-sm">
        <p className="text-base font-semibold">
          {t(`settings.general.doubleTapFn.conflict.${action}`)}
        </p>
        <p>{t("settings.general.doubleTapFn.conflict.fix")}</p>
      </div>
      <Button
        variant="warning"
        size="lg"
        className="shrink-0"
        onClick={() => void openSettings()}
      >
        {t("settings.general.doubleTapFn.conflict.open")}
      </Button>
    </div>
  );
};
