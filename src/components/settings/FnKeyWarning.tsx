import React, { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { TriangleAlert } from "lucide-react";
import { toast } from "sonner";
import { commands, type FnKeyAction } from "@/bindings";
import { Button } from "../ui/Button";

/**
 * Warns that macOS also acts on the Fn key, which Kotha cannot prevent. Render
 * only while double-tap Fn is on. Rechecks when the window regains focus, so
 * the warning disappears after the user fixes it in System Settings.
 */
export const FnKeyWarning: React.FC = () => {
  const { t } = useTranslation();
  const [action, setAction] = useState<FnKeyAction | null>(null);

  const refresh = useCallback(async () => {
    const result = await commands.getFnKeyAction();
    if (result.status === "ok") {
      setAction(result.data);
    } else {
      console.warn(result.error);
    }
  }, []);

  useEffect(() => {
    void refresh();
    const unlisten = getCurrentWindow().onFocusChanged(({ payload }) => {
      if (payload) void refresh();
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, [refresh]);

  if (action === null || action === "do_nothing") return null;

  const openSettings = async () => {
    const result = await commands.openKeyboardSettings();
    if (result.status === "error") {
      toast.error(t("settings.general.doubleTapFn.conflict.openError"), {
        description: result.error,
      });
    }
  };

  return (
    <div
      role="status"
      className="flex items-center gap-3 bg-warning/10 px-4 py-3"
    >
      <TriangleAlert className="h-5 w-5 shrink-0 text-warning" />
      <div className="min-w-0 flex-1 text-sm">
        <p className="font-medium">
          {t(`settings.general.doubleTapFn.conflict.${action}`)}
        </p>
        <p className="text-mid-gray">
          {t("settings.general.doubleTapFn.conflict.fix")}
        </p>
      </div>
      <Button
        variant="warning"
        size="sm"
        className="shrink-0"
        onClick={() => void openSettings()}
      >
        {t("settings.general.doubleTapFn.conflict.open")}
      </Button>
    </div>
  );
};
