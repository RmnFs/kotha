import React from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Button } from "../ui/Button";
import { SettingContainer } from "../ui/SettingContainer";

interface FolderRowProps {
  title: string;
  description: string;
  open: () => Promise<{ status: string; error?: unknown }>;
}

/** A row with a button that opens a folder in the file manager. */
export const FolderRow: React.FC<FolderRowProps> = ({
  title,
  description,
  open,
}) => {
  const { t } = useTranslation();

  const handleOpen = async () => {
    const result = await open();
    if (result.status === "error") {
      toast.error(t("errors.openFolder"), {
        description: String(result.error),
      });
    }
  };

  return (
    <SettingContainer title={title} description={description}>
      <Button
        variant="secondary"
        size="row"
        className="min-w-22"
        aria-label={`${t("common.open")}: ${title}`}
        onClick={() => void handleOpen()}
      >
        {t("common.open")}
      </Button>
    </SettingContainer>
  );
};
