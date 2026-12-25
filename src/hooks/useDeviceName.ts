import { useTranslation } from "react-i18next";
import { useOsType } from "@/hooks/useOsType";

/** "this Mac" on a Mac and "this device" elsewhere, to use in a sentence. */
export const useDeviceName = (): string => {
  const { t } = useTranslation();
  return t("common.thisDevice", { context: useOsType() });
};
