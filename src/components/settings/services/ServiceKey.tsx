import React, { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { openUrl } from "@tauri-apps/plugin-opener";
import { TriangleAlert } from "lucide-react";
import { commands, type KeyCheck } from "@/bindings";
import { useSave } from "@/hooks/useSave";
import { useSettings } from "@/hooks/useSettings";
import { KEY_PAGES, type ServiceId } from "@/lib/constants/services";
import { Button } from "../../ui/Button";
import { Input } from "../../ui/Input";
import { SettingContainer } from "../../ui/SettingContainer";

interface ServiceKeyProps {
  service: ServiceId;
  description: string;
}

/**
 * The key of one online service, and a button that asks the service whether it
 * accepts it. Give it `key={service}`, so a half-typed key never moves to
 * another service.
 */
export const ServiceKey: React.FC<ServiceKeyProps> = ({
  service,
  description,
}) => {
  const { t } = useTranslation();
  const save = useSave();
  const { settings } = useSettings();
  // Deepgram's key is stored apart. English and Bangla share all of them.
  const saved =
    (service === "deepgram"
      ? settings?.bangla_stt_api_keys
      : settings?.bangla_romanization_api_keys)?.[service] ?? "";
  const [draft, setDraft] = useState(saved);
  const [answer, setAnswer] = useState<KeyCheck | "checking" | null>(null);
  // Leaving the field and pressing Check happen together. The second waits for
  // the first, so the new key is the one that gets checked.
  const saving = useRef({ key: saved, done: Promise.resolve(true) });

  useEffect(() => {
    setDraft(saved);
    saving.current.key = saved;
  }, [saved]);

  const store = () => {
    const key = draft.trim();
    if (key !== saving.current.key) {
      const done = save(
        service === "gemini"
          ? commands.changeBanglaRomanizationApiKeySetting(service, key)
          : commands.changeBanglaSttApiKeySetting(service, key),
      ).then((worked) => {
        if (!worked) saving.current.key = saved;
        return worked;
      });
      saving.current = { key, done };
    }
    return saving.current.done;
  };

  const check = async () => {
    setAnswer("checking");
    const worked = await store();
    setAnswer(worked ? await commands.checkServiceKey(service) : null);
  };

  const name = t(`common.services.${service}`);
  const hasKey = Boolean(draft.trim());
  const failed = answer && !["checking", "works"].includes(answer);
  const button = !hasKey
    ? "get"
    : answer === "checking" || answer === "works"
      ? answer
      : "check";

  return (
    <SettingContainer
      title={t("settings.serviceKey.title", { service: name })}
      description={
        <>
          {description}
          <span aria-live="polite">
            {failed && (
              <span className="flex items-start gap-1.5 pt-0.5 font-semibold text-error">
                <TriangleAlert
                  aria-hidden="true"
                  className="mt-px h-4 w-4 shrink-0"
                />
                {t(`settings.serviceKey.answer.${answer}`, { service: name })}
              </span>
            )}
          </span>
        </>
      }
    >
      <div className="flex flex-wrap items-center gap-2">
        <Input
          type="password"
          value={draft}
          onChange={(event) => {
            setDraft(event.target.value);
            setAnswer(null);
          }}
          onBlur={() => void store()}
          onKeyDown={(event) => {
            if (event.key === "Enter") event.currentTarget.blur();
          }}
          placeholder={t("settings.serviceKey.placeholder")}
          aria-label={t("settings.serviceKey.title", { service: name })}
          autoComplete="off"
          spellCheck={false}
          className="min-h-9 w-56 max-w-full"
        />
        <Button
          variant="secondary"
          size="row"
          className="min-w-22"
          disabled={answer === "checking"}
          aria-label={`${t(`settings.serviceKey.${button}`)}: ${name}`}
          onClick={() => void (hasKey ? check() : openUrl(KEY_PAGES[service]))}
        >
          {t(`settings.serviceKey.${button}`)}
        </Button>
      </div>
    </SettingContainer>
  );
};
