import React, { useState } from "react";
import { Trans, useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import { useSave } from "@/hooks/useSave";
import { useSettings } from "@/hooks/useSettings";
import { Button } from "../../ui/Button";
import { Dropdown } from "../../ui/Dropdown";
import { Input } from "../../ui/Input";
import { SettingContainer } from "../../ui/SettingContainer";
import { Textarea } from "../../ui/Textarea";

interface Draft {
  /** The saved instructions being changed, or null for new ones. */
  id: string | null;
  name: string;
  text: string;
}

const KEY = "settings.debug.cleanUp.prompts";

/** What the AI should fix: choose saved instructions, or write your own. */
export const CleanUpPrompts: React.FC = () => {
  const { t } = useTranslation();
  const save = useSave();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const [draft, setDraft] = useState<Draft | null>(null);

  const prompts = getSetting("post_process_prompts") ?? [];
  const selectedId = getSetting("post_process_selected_prompt_id") ?? "";
  const selected = prompts.find((prompt) => prompt.id === selectedId);
  const name = draft?.name.trim() ?? "";
  const text = draft?.text.trim() ?? "";

  const store = async () => {
    if (!draft) return;
    let newId: string | null = null;
    const saved = await save(
      draft.id === null
        ? commands.addPostProcessPrompt(name, text).then((result) => {
            if (result.status === "ok") newId = result.data.id;
            return result;
          })
        : commands.updatePostProcessPrompt(draft.id, name, text),
    );
    if (!saved) return;
    setDraft(null);
    if (newId) await updateSetting("post_process_selected_prompt_id", newId);
  };

  const remove = async (id: string) => {
    if (await save(commands.deletePostProcessPrompt(id))) setDraft(null);
  };

  return (
    <>
      <SettingContainer
        title={t(`${KEY}.title`)}
        description={t(`${KEY}.description`)}
      >
        <div className="flex flex-wrap items-center gap-2">
          <Dropdown
            selectedValue={selectedId || null}
            options={prompts.map((prompt) => ({
              value: prompt.id,
              label: prompt.name,
            }))}
            onSelect={(id) => {
              void updateSetting("post_process_selected_prompt_id", id);
              setDraft(null);
            }}
            placeholder={t(`${KEY}.choose`)}
            disabled={isUpdating("post_process_selected_prompt_id")}
          />
          {selected && (
            <Button
              variant="secondary"
              size="row"
              onClick={() =>
                setDraft({
                  id: selected.id,
                  name: selected.name,
                  text: selected.prompt,
                })
              }
            >
              {t(`${KEY}.edit`)}
            </Button>
          )}
          <Button
            variant="secondary"
            size="row"
            onClick={() => setDraft({ id: null, name: "", text: "" })}
          >
            {t(`${KEY}.new`)}
          </Button>
        </div>
      </SettingContainer>
      {draft && (
        <div className="flex flex-col gap-3 border-b border-border py-3">
          <label className="flex flex-col gap-1 text-sm font-semibold">
            {t(`${KEY}.name`)}
            <Input
              value={draft.name}
              onChange={(event) =>
                setDraft({ ...draft, name: event.target.value })
              }
              className="min-h-9"
            />
          </label>
          <label className="flex flex-col gap-1 text-sm font-semibold">
            {t(`${KEY}.text`)}
            <Textarea
              value={draft.text}
              onChange={(event) =>
                setDraft({ ...draft, text: event.target.value })
              }
              rows={6}
            />
          </label>
          <p className="text-sm text-mid-gray">
            <Trans i18nKey={`${KEY}.tip`} components={{ code: <code /> }} />
          </p>
          <div className="flex flex-wrap gap-2">
            <Button
              size="row"
              disabled={!name || !text}
              onClick={() => void store()}
            >
              {t("common.save")}
            </Button>
            <Button
              variant="secondary"
              size="row"
              onClick={() => setDraft(null)}
            >
              {t("common.cancel")}
            </Button>
            {draft.id !== null && prompts.length > 1 && (
              <Button
                variant="ghost"
                size="row"
                onClick={() => void remove(draft.id!)}
              >
                {t("common.delete")}
              </Button>
            )}
          </div>
        </div>
      )}
    </>
  );
};
