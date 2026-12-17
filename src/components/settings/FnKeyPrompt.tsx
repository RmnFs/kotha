import React from "react";
import { useTranslation } from "react-i18next";
import type { FnKeyAction } from "@/bindings";
import { useOpenKeyboardSettings } from "../../hooks/useFnKeyAction";
import { Dialog } from "../ui/Dialog";
import { Button } from "../ui/Button";

interface FnKeyPromptProps {
  /** What macOS does with Fn. Null or "do_nothing" keeps the prompt closed. */
  action: FnKeyAction | null;
  onClose: () => void;
}

/**
 * Asks for the macOS Fn key to be set to Do Nothing right after double-tap Fn
 * is turned on. `FnKeyWarning` stays in settings if the user skips this.
 */
export const FnKeyPrompt: React.FC<FnKeyPromptProps> = ({
  action,
  onClose,
}) => {
  const { t } = useTranslation();
  const openSettings = useOpenKeyboardSettings();

  if (action === null || action === "do_nothing") return null;

  return (
    <Dialog
      open
      title={t("settings.general.doubleTapFn.prompt.title")}
      closeLabel={t("common.close")}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
      contentFades={false}
      className="max-w-md"
      footer={
        <>
          <Button variant="secondary" onClick={onClose}>
            {t("settings.general.doubleTapFn.prompt.later")}
          </Button>
          <Button
            onClick={() => {
              onClose();
              void openSettings();
            }}
          >
            {t("settings.general.doubleTapFn.conflict.open")}
          </Button>
        </>
      }
    >
      <div className="space-y-2 text-sm">
        <p className="font-medium">
          {t("settings.general.doubleTapFn.conflict.fix")}
        </p>
        <p className="text-mid-gray">
          {t(`settings.general.doubleTapFn.conflict.${action}`)}
          {". "}
          {t(`settings.general.doubleTapFn.prompt.effect.${action}`)}
        </p>
      </div>
    </Dialog>
  );
};
