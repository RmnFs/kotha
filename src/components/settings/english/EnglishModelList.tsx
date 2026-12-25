import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import type { ModelInfo } from "@/bindings";
import { supportsLanguageCode } from "@/lib/constants/languages";
import {
  getTranslatedModelDescription,
  getTranslatedModelName,
} from "@/lib/utils/modelTranslation";
import { useModelStore } from "@/stores/modelStore";
import { Button } from "../../ui/Button";
import { Input } from "../../ui/Input";
import { SettingContainer } from "../../ui/SettingContainer";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { ModelRow } from "../models/ModelRow";
import { isOnDisk, useEnglishModels } from "./useEnglishModels";

// Older .bin/ONNX downloads that the catalog replaced. They keep working when
// already on disk, but are no longer offered.
const isLegacyModel = (model: ModelInfo): boolean =>
  typeof model.source === "object" && "Url" in model.source;

/** Every model for the English shortcut, by its real name. */
export const EnglishModelList: React.FC = () => {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const { models, rowProps, describe } = useEnglishModels();
  const { isRescanning, rescanLocalModels } = useModelStore();

  // Anything on disk always shows, whatever language it does, so nobody loses
  // a model they already have. The rest must do English.
  const offered = models
    .filter(
      (model) =>
        isOnDisk(model) ||
        rowProps(model).status !== "downloadable" ||
        (!isLegacyModel(model) &&
          supportsLanguageCode(model.supported_languages, "en")),
    )
    .sort(
      (a, b) =>
        Number(b.is_recommended) - Number(a.is_recommended) ||
        Number(a.is_custom) - Number(b.is_custom),
    );
  const search = query.trim().toLowerCase();
  const visible = offered.filter((model) =>
    `${getTranslatedModelName(model, t)} ${getTranslatedModelDescription(model, t)}`
      .toLowerCase()
      .includes(search),
  );

  return (
    <SettingsGroup title={t("settings.english.list.group")}>
      <SettingContainer
        title={t("settings.english.list.title")}
        description={t("settings.english.list.description", {
          count: offered.length,
        })}
      >
        <Button
          variant="secondary"
          size="row"
          className="min-w-22"
          aria-expanded={open}
          onClick={() => {
            setOpen(!open);
            setQuery("");
          }}
        >
          {t(`settings.english.list.${open ? "hide" : "show"}`)}
        </Button>
      </SettingContainer>
      {open && (
        <>
          <SettingContainer title={t("settings.english.list.find")}>
            <Input
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder={t("settings.english.list.findPlaceholder")}
              aria-label={t("settings.english.list.find")}
              className="min-h-9 w-60 max-w-full"
            />
          </SettingContainer>
          {visible.map((model) => (
            <ModelRow
              key={model.id}
              name={getTranslatedModelName(model, t)}
              description={describe(model)}
              {...rowProps(model)}
            />
          ))}
          {visible.length === 0 && (
            <p className="border-b border-border py-3 text-base text-mid-gray">
              {t("settings.english.list.noMatch")}
            </p>
          )}
          <SettingContainer
            title={t("settings.english.list.rescan.title")}
            description={t("settings.english.list.rescan.description")}
          >
            <Button
              variant="secondary"
              size="row"
              disabled={isRescanning}
              onClick={() => void rescanLocalModels()}
            >
              {t("settings.english.list.rescan.button")}
            </Button>
          </SettingContainer>
        </>
      )}
    </SettingsGroup>
  );
};
