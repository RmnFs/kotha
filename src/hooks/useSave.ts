import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { useSettings } from "@/hooks/useSettings";

/**
 * Runs a settings command, shows a message if it fails, and loads the settings
 * again. Tells whether it worked.
 */
export const useSave = () => {
  const { t } = useTranslation();
  const { refreshSettings } = useSettings();
  return async (
    operation: Promise<{ status: string; error?: string } | void | null>,
  ): Promise<boolean> => {
    let saved = true;
    try {
      const result = await operation;
      if (result?.status === "error") throw new Error(result.error);
    } catch (error) {
      saved = false;
      toast.error(t("errors.save"), { description: String(error) });
    }
    await refreshSettings();
    return saved;
  };
};
