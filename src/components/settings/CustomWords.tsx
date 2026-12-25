import React, { useState } from "react";
import { X } from "lucide-react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { useSettings } from "../../hooks/useSettings";
import { Input } from "../ui/Input";
import { SettingContainer } from "../ui/SettingContainer";

const MAX_WORD_LENGTH = 50;

/** One word, or several separated by commas. A word can have spaces in it. */
const parseWords = (text: string): string[] =>
  text
    .split(",")
    .map((word) =>
      word
        .replace(/[<>"']/g, "")
        .replace(/\s+/g, " ")
        .trim(),
    )
    .filter(Boolean);

/** Names Kotha should spell the user's way in English. */
export const CustomWords: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const [draft, setDraft] = useState("");
  const words = getSetting("custom_words") ?? [];
  const updating = isUpdating("custom_words");

  const add = () => {
    const typed = parseWords(draft);
    const tooLong = typed.find((word) => word.length > MAX_WORD_LENGTH);
    if (tooLong) {
      toast.error(t("settings.english.words.tooLong"), {
        description: tooLong,
      });
      return;
    }
    setDraft("");
    const next = [...new Set([...words, ...typed])];
    if (next.length > words.length) void updateSetting("custom_words", next);
  };

  return (
    <SettingContainer
      stacked
      title={t("settings.english.words.custom")}
      description={t("settings.english.words.description")}
    >
      <ul className="flex flex-wrap gap-1.5">
        {words.map((word) => (
          <li
            key={word}
            className="flex min-h-9 items-center rounded-lg bg-control ps-3 text-sm font-semibold"
          >
            {word}
            <button
              type="button"
              disabled={updating}
              aria-label={t("settings.english.words.remove", { word })}
              onClick={() =>
                void updateSetting(
                  "custom_words",
                  words.filter((other) => other !== word),
                )
              }
              className="flex h-9 w-8 cursor-pointer items-center justify-center rounded-lg hover:bg-logo-primary/25"
            >
              <X aria-hidden="true" className="h-3.5 w-3.5" strokeWidth={2.5} />
            </button>
          </li>
        ))}
        <li>
          <Input
            value={draft}
            onChange={(event) => setDraft(event.target.value)}
            // Also when leaving the field, so a typed word is never lost.
            onBlur={add}
            onKeyDown={(event) => {
              if (event.key === "Enter") add();
            }}
            placeholder={t("settings.english.words.add")}
            aria-label={t("settings.english.words.add")}
            spellCheck={false}
            className="min-h-9 w-36"
          />
        </li>
      </ul>
    </SettingContainer>
  );
};
