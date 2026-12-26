import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import type { ModelInfo } from "@/bindings";
import { useEnglish } from "@/hooks/useEnglish";
import { formatModelSize } from "@/lib/utils/format";
import { getTranslatedModelName } from "@/lib/utils/modelTranslation";
import { ChoiceCards } from "../../ui/ChoiceCards";
import { ModelRow } from "../models/ModelRow";
import { isOnDisk, useEnglishModels } from "./useEnglishModels";
import { useEnglishStyles } from "./useEnglishStyles";

/** Three plain choices in place of a list of model names. */
export const EnglishStyles: React.FC = () => {
  const { t } = useTranslation();
  const { activeModel } = useEnglish();
  const { switchingId, use, rowProps } = useEnglishModels();
  const [viewedId, setViewedId] = useState<string | null>(null);

  const styles = useEnglishStyles();
  const find = (id: string | null | undefined) =>
    styles.find(({ model }) => model.id === id);
  const isLoading = ({ model }: { model: ModelInfo }) =>
    !["downloadable", "available", "active", "switching"].includes(
      rowProps(model).status,
    );

  const current = find(activeModel?.id);
  // One that is not on disk: just chosen, or already downloading.
  const viewed = find(viewedId) ?? styles.find(isLoading);
  const wanted = viewed && !isOnDisk(viewed.model) ? viewed : null;
  const label = (style: string) => t(`settings.english.styles.${style}.label`);

  return (
    <>
      <ChoiceCards
        label={t("settings.english.styles.title")}
        value={(wanted ?? find(switchingId) ?? current)?.model.id ?? null}
        options={styles.map(({ style, model }) => ({
          value: model.id,
          label: label(style),
          text: t(`settings.english.styles.${style}.text`),
          note: isOnDisk(model)
            ? t("settings.place.downloaded")
            : t("settings.place.download", {
                size: formatModelSize(Number(model.size_mb)),
              }),
        }))}
        onChange={(id) => {
          const style = find(id);
          setViewedId(id);
          if (style && isOnDisk(style.model)) void use(id);
        }}
      />
      {wanted && (
        <ModelRow
          name={t("settings.english.styles.download", {
            style: label(wanted.style),
          })}
          description={
            activeModel
              ? t("settings.english.styles.keepsUsing", {
                  style: current
                    ? label(current.style)
                    : getTranslatedModelName(activeModel, t),
                })
              : t("settings.english.styles.startsWhenDone")
          }
          {...rowProps(wanted.model)}
        />
      )}
      {activeModel && !current && (
        <p className="pt-3 text-sm text-mid-gray">
          {t("settings.english.styles.other", {
            model: getTranslatedModelName(activeModel, t),
          })}
        </p>
      )}
    </>
  );
};
