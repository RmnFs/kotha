import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { toast } from "sonner";
import { commands, type FnKeyAction } from "@/bindings";

/** What macOS does with the Fn key, or null when it cannot be read. */
export const readFnKeyAction = async (): Promise<FnKeyAction | null> => {
  const result = await commands.getFnKeyAction();
  if (result.status === "ok") return result.data;
  console.warn(result.error);
  return null;
};

/** The current action, read again whenever the window regains focus. */
export const useFnKeyAction = (): FnKeyAction | null => {
  const [action, setAction] = useState<FnKeyAction | null>(null);

  useEffect(() => {
    const refresh = async () => {
      const current = await readFnKeyAction();
      if (current) setAction(current);
    };
    void refresh();
    const unlisten = getCurrentWindow().onFocusChanged(({ payload }) => {
      if (payload) void refresh();
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);

  return action;
};

/** Opens the macOS Keyboard settings and explains a failure. */
export const useOpenKeyboardSettings = () => {
  const { t } = useTranslation();
  return useCallback(async () => {
    const result = await commands.openKeyboardSettings();
    if (result.status === "error") {
      toast.error(t("settings.general.doubleTapFn.conflict.openError"), {
        description: result.error,
      });
    }
  }, [t]);
};
