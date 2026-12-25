import React, { useState, useEffect } from "react";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import { Dropdown } from "../ui/Dropdown";
import { SettingContainer } from "../ui/SettingContainer";
import { useSettings } from "../../hooks/useSettings";

export const ClamshellMicrophoneSelector: React.FC = React.memo(() => {
  const { t } = useTranslation();
  const {
    getSetting,
    updateSetting,
    isUpdating,
    isLoading,
    audioDevices,
    refreshAudioDevices,
  } = useSettings();

  const [isLaptop, setIsLaptop] = useState<boolean>(false);

  useEffect(() => {
    const checkIsLaptop = async () => {
      try {
        const result = await commands.isLaptop();
        if (result.status === "ok") {
          setIsLaptop(result.data);
        } else {
          setIsLaptop(false);
        }
      } catch (error) {
        console.error("Failed to check if device is laptop:", error);
        setIsLaptop(false);
      }
    };

    checkIsLaptop();
  }, []);

  // Only render on laptops
  if (!isLaptop) {
    return null;
  }

  const selectedClamshellMicrophone =
    getSetting("clamshell_microphone") === "default"
      ? "Default"
      : getSetting("clamshell_microphone") || "Default";

  const handleClamshellMicrophoneSelect = async (deviceName: string) => {
    await updateSetting("clamshell_microphone", deviceName);
  };

  const microphoneOptions = audioDevices.map((device) => ({
    value: device.name,
    // Without a choice of its own, Kotha uses the microphone chosen above.
    label:
      device.name === "Default"
        ? t("settings.sound.lidClosed.same")
        : device.name,
  }));

  return (
    <SettingContainer
      title={t("settings.sound.lidClosed.title")}
      description={t("settings.sound.lidClosed.description")}
    >
      <Dropdown
        options={microphoneOptions}
        selectedValue={selectedClamshellMicrophone}
        onSelect={handleClamshellMicrophoneSelect}
        placeholder={
          isLoading || audioDevices.length === 0
            ? t("common.loading")
            : t("settings.sound.microphone.placeholder")
        }
        disabled={
          isUpdating("clamshell_microphone") ||
          isLoading ||
          audioDevices.length === 0
        }
        onRefresh={refreshAudioDevices}
      />
    </SettingContainer>
  );
});

ClamshellMicrophoneSelector.displayName = "ClamshellMicrophoneSelector";
