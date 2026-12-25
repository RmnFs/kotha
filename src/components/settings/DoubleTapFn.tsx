import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { commands } from "@/bindings";
import type { DoubleTapFn as DoubleTapFnValue, FnKeyAction } from "@/bindings";
import { Button } from "../ui/Button";
import { SettingContainer } from "../ui/SettingContainer";
import { ToggleSwitch } from "../ui/ToggleSwitch";
import { useSettings } from "../../hooks/useSettings";
import { readFnKeyAction } from "../../hooks/useFnKeyAction";
import { FnKeyPrompt } from "./FnKeyPrompt";

type TapOrder = Exclude<DoubleTapFnValue, "off">;

// The backend stores only "off" while this is turned off, so remember which
// language came first for when the user turns it on again.
const ORDER_STORAGE_KEY = "kotha-double-tap-order";

const rememberedOrder = (): TapOrder =>
  localStorage.getItem(ORDER_STORAGE_KEY) === "bangla_and_local"
    ? "bangla_and_local"
    : "local_and_bangla";

/**
 * Turns on tapping Fn to talk, and chooses which language a double tap types.
 * A triple tap types the other one. Render on macOS only.
 */
export const DoubleTapFn: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, refreshSettings } = useSettings();
  const [isSaving, setIsSaving] = useState(false);
  const [promptAction, setPromptAction] = useState<FnKeyAction | null>(null);
  const selected = getSetting("double_tap_fn") ?? "off";
  const supported = getSetting("keyboard_implementation") === "handy_keys";
  const enabled = supported && selected !== "off";

  // The backend keeps the previous choice when the Fn listener cannot start,
  // so always reload the stored value and explain a failure.
  const save = async (action: DoubleTapFnValue) => {
    const turningOn = selected === "off" && action !== "off";
    const order = action === "off" ? selected : action;
    if (order !== "off") localStorage.setItem(ORDER_STORAGE_KEY, order);
    setIsSaving(true);
    try {
      const result = await commands.changeDoubleTapFnSetting(action);
      if (result.status === "error") {
        toast.error(t("settings.shortcuts.fn.saveError"), {
          description: result.error,
        });
      } else if (turningOn) {
        setPromptAction(await readFnKeyAction());
      }
      await refreshSettings();
    } finally {
      setIsSaving(false);
    }
  };

  const other: Record<TapOrder, TapOrder> = {
    local_and_bangla: "bangla_and_local",
    bangla_and_local: "local_and_bangla",
  };
  const names = [t("sidebar.english"), "বাংলা"];
  if (selected === "bangla_and_local") names.reverse();

  return (
    <>
      <ToggleSwitch
        checked={enabled}
        onChange={(on) => void save(on ? rememberedOrder() : "off")}
        disabled={!supported || isSaving}
        label={t("settings.shortcuts.fn.label")}
        description={t(
          `settings.shortcuts.fn.${supported ? "description" : "requiresHandyKeys"}`,
        )}
      />
      {enabled && (
        <>
          {names.map((name, index) => (
            <SettingContainer
              key={name}
              title={name}
              description={t(`settings.shortcuts.fn.taps.${index + 2}`)}
            >
              <div aria-hidden="true" className="flex gap-1.5">
                {Array.from({ length: index + 2 }, (_, tap) => (
                  <kbd
                    key={tap}
                    className="flex h-8 min-w-8 items-center justify-center rounded-lg border border-border px-2 font-[inherit] text-sm font-semibold"
                  >
                    {t("settings.shortcuts.fn.key")}
                  </kbd>
                ))}
              </div>
            </SettingContainer>
          ))}
          <SettingContainer
            title={t("settings.shortcuts.fn.swap.title")}
            description={t("settings.shortcuts.fn.swap.description")}
          >
            <Button
              variant="secondary"
              size="row"
              className="min-w-22"
              disabled={isSaving}
              onClick={() => void save(other[selected])}
            >
              {t("settings.shortcuts.fn.swap.button")}
            </Button>
          </SettingContainer>
        </>
      )}
      <FnKeyPrompt
        action={promptAction}
        onClose={() => setPromptAction(null)}
      />
    </>
  );
};
