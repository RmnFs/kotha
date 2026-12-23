import React, { useCallback, useEffect, useRef, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { readFile } from "@tauri-apps/plugin-fs";
import { Pause, Play, RotateCw, Star, Trash2 } from "lucide-react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import {
  commands,
  events,
  type HistoryEntry,
  type HistoryUpdatePayload,
} from "@/bindings";
import { useOsType } from "@/hooks/useOsType";
import { formatRecentDate } from "@/utils/dateFormat";
import { AudioPlayer, AudioPlayerGroup } from "../../ui/AudioPlayer";
import { Button } from "../../ui/Button";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { SettingsPage } from "../../ui/SettingsPage";
import { FolderRow } from "../FolderRow";

const IconButton: React.FC<{
  onClick: () => void;
  label: string;
  disabled?: boolean;
  pressed?: boolean;
  children: React.ReactNode;
}> = ({ onClick, label, disabled, pressed, children }) => (
  <button
    type="button"
    onClick={onClick}
    disabled={disabled}
    aria-label={label}
    aria-pressed={pressed}
    title={label}
    className="flex h-9 w-9 cursor-pointer items-center justify-center rounded-lg text-text transition-colors hover:bg-control disabled:cursor-not-allowed disabled:opacity-40"
  >
    {children}
  </button>
);

const PAGE_SIZE = 30;

export const HistorySettings: React.FC = () => {
  const { t } = useTranslation();
  const osType = useOsType();
  const [entries, setEntries] = useState<HistoryEntry[]>([]);
  const [loading, setLoading] = useState(true);
  const [hasMore, setHasMore] = useState(true);
  const sentinelRef = useRef<HTMLDivElement>(null);
  const entriesRef = useRef<HistoryEntry[]>([]);
  const loadingRef = useRef(false);

  // Keep ref in sync for use in IntersectionObserver callback
  useEffect(() => {
    entriesRef.current = entries;
  }, [entries]);

  const loadPage = useCallback(async (cursor?: number) => {
    const isFirstPage = cursor === undefined;
    if (!isFirstPage && loadingRef.current) return;
    loadingRef.current = true;

    if (isFirstPage) setLoading(true);

    try {
      const result = await commands.getHistoryEntries(
        cursor ?? null,
        PAGE_SIZE,
      );
      if (result.status === "ok") {
        const { entries: newEntries, has_more } = result.data;
        setEntries((prev) =>
          isFirstPage ? newEntries : [...prev, ...newEntries],
        );
        setHasMore(has_more);
      }
    } catch (error) {
      console.error("Failed to load history entries:", error);
    } finally {
      setLoading(false);
      loadingRef.current = false;
    }
  }, []);

  // Initial load
  useEffect(() => {
    loadPage();
  }, [loadPage]);

  // Infinite scroll via IntersectionObserver
  useEffect(() => {
    if (loading) return;

    const sentinel = sentinelRef.current;
    if (!sentinel || !hasMore) return;

    const observer = new IntersectionObserver(
      (observerEntries) => {
        const first = observerEntries[0];
        if (first.isIntersecting) {
          const lastEntry = entriesRef.current[entriesRef.current.length - 1];
          if (lastEntry) {
            loadPage(lastEntry.id);
          }
        }
      },
      { threshold: 0 },
    );

    observer.observe(sentinel);
    return () => observer.disconnect();
  }, [loading, hasMore, loadPage]);

  // Listen for new entries added from the transcription pipeline
  useEffect(() => {
    const unlisten = events.historyUpdatePayload.listen((event) => {
      const payload: HistoryUpdatePayload = event.payload;
      if (payload.action === "added") {
        setEntries((prev) => [payload.entry, ...prev]);
      } else if (payload.action === "updated") {
        setEntries((prev) =>
          prev.map((e) => (e.id === payload.entry.id ? payload.entry : e)),
        );
      }
      // "deleted" and "toggled" are handled by optimistic updates only,
      // so we intentionally ignore them here to avoid double-mutation.
    });

    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);

  const toggleSaved = async (id: number) => {
    // Optimistic update
    setEntries((prev) =>
      prev.map((e) => (e.id === id ? { ...e, saved: !e.saved } : e)),
    );
    try {
      const result = await commands.toggleHistoryEntrySaved(id);
      if (result.status !== "ok") {
        // Revert on failure
        setEntries((prev) =>
          prev.map((e) => (e.id === id ? { ...e, saved: !e.saved } : e)),
        );
      }
    } catch (error) {
      console.error("Failed to toggle saved status:", error);
      // Revert on failure
      setEntries((prev) =>
        prev.map((e) => (e.id === id ? { ...e, saved: !e.saved } : e)),
      );
    }
  };

  const copyToClipboard = async (text: string) => {
    try {
      await navigator.clipboard.writeText(text);
    } catch (error) {
      console.error("Failed to copy to clipboard:", error);
    }
  };

  const getAudioUrl = useCallback(
    async (fileName: string) => {
      try {
        const result = await commands.getAudioFilePath(fileName);
        if (result.status === "ok") {
          if (osType === "linux") {
            const fileData = await readFile(result.data);
            const blob = new Blob([fileData], { type: "audio/wav" });
            return URL.createObjectURL(blob);
          }
          return convertFileSrc(result.data, "asset");
        }
        return null;
      } catch (error) {
        console.error("Failed to get audio file path:", error);
        return null;
      }
    },
    [osType],
  );

  const deleteAudioEntry = async (id: number) => {
    // Optimistically remove
    setEntries((prev) => prev.filter((e) => e.id !== id));
    try {
      const result = await commands.deleteHistoryEntry(id);
      if (result.status !== "ok") {
        // Reload on failure
        loadPage();
      }
    } catch (error) {
      console.error("Failed to delete entry:", error);
      loadPage();
    }
  };

  const retryHistoryEntry = async (id: number) => {
    const result = await commands.retryHistoryEntryTranscription(id);
    if (result.status !== "ok") {
      throw new Error(String(result.error));
    }
  };

  let content: React.ReactNode;

  if (loading) {
    content = (
      <p className="py-3 text-base text-mid-gray">
        {t("settings.history.loading")}
      </p>
    );
  } else if (entries.length === 0) {
    content = (
      <p className="py-3 text-base text-mid-gray">
        {t("settings.history.empty")}
      </p>
    );
  } else {
    content = (
      <>
        <AudioPlayerGroup>
          {entries.map((entry) => (
            <HistoryEntryRow
              key={entry.id}
              entry={entry}
              onToggleSaved={() => toggleSaved(entry.id)}
              onCopyText={() => copyToClipboard(entry.transcription_text)}
              getAudioUrl={getAudioUrl}
              deleteAudio={deleteAudioEntry}
              retryTranscription={retryHistoryEntry}
            />
          ))}
        </AudioPlayerGroup>
        {/* Sentinel for infinite scroll */}
        <div ref={sentinelRef} className="h-1" />
      </>
    );
  }

  return (
    <SettingsPage title={t("settings.history.title")}>
      <SettingsGroup>{content}</SettingsGroup>
      <SettingsGroup>
        <FolderRow
          title={t("settings.history.recordingsFolder.title")}
          description={t("settings.history.recordingsFolder.description", {
            context: osType,
          })}
          open={commands.openRecordingsFolder}
        />
      </SettingsGroup>
    </SettingsPage>
  );
};

interface HistoryEntryProps {
  entry: HistoryEntry;
  onToggleSaved: () => void;
  onCopyText: () => void;
  getAudioUrl: (fileName: string) => Promise<string | null>;
  deleteAudio: (id: number) => Promise<void>;
  retryTranscription: (id: number) => Promise<void>;
}

const HistoryEntryRow: React.FC<HistoryEntryProps> = ({
  entry,
  onToggleSaved,
  onCopyText,
  getAudioUrl,
  deleteAudio,
  retryTranscription,
}) => {
  const { t, i18n } = useTranslation();
  const [showCopied, setShowCopied] = useState(false);
  const [retrying, setRetrying] = useState(false);

  const hasTranscription = entry.transcription_text.trim().length > 0;

  const handleLoadAudio = useCallback(
    () => getAudioUrl(entry.file_name),
    [getAudioUrl, entry.file_name],
  );

  const handleCopyText = () => {
    if (!hasTranscription) {
      return;
    }

    onCopyText();
    setShowCopied(true);
    setTimeout(() => setShowCopied(false), 2000);
  };

  const handleDeleteEntry = async () => {
    try {
      await deleteAudio(entry.id);
    } catch (error) {
      console.error("Failed to delete entry:", error);
      toast.error(t("settings.history.deleteError"));
    }
  };

  const handleRetranscribe = async () => {
    try {
      setRetrying(true);
      await retryTranscription(entry.id);
    } catch (error) {
      console.error("Failed to re-transcribe:", error);
      toast.error(t("settings.history.retranscribeError"));
    } finally {
      setRetrying(false);
    }
  };

  const when = formatRecentDate(entry.timestamp, i18n.language);
  const date = when.day
    ? t(`settings.history.${when.day}`, { time: when.time })
    : when.full;
  const text = hasTranscription
    ? entry.transcription_text
    : t("settings.history.failed");
  // Say which entry each button belongs to, without reading out a whole speech.
  const label = (action: string) =>
    `${action}: ${text.length > 60 ? `${text.slice(0, 60)}…` : text}`;

  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5 border-b border-border py-3">
      <span className="w-9 shrink-0 text-sm font-bold text-mid-gray">
        {t(`overlay.language.${entry.is_bangla ? "bn" : "en"}`)}
      </span>
      <div className="min-w-0 flex-[1_1_13rem]">
        <p
          className={`whitespace-pre-wrap break-words text-[17px] font-medium leading-6 ${
            hasTranscription ? "cursor-text select-text" : ""
          }`}
        >
          {text}
        </p>
        <p className="text-sm text-mid-gray" aria-live="polite">
          {retrying ? t("settings.history.transcribing") : date}
        </p>
      </div>
      <AudioPlayer onLoadRequest={handleLoadAudio}>
        {({ isPlaying, isLoading, toggle, seekBar }) => (
          <>
            <div className="ms-auto flex shrink-0 items-center">
              <IconButton
                onClick={toggle}
                disabled={isLoading}
                label={label(
                  t(isPlaying ? "common.audio.pause" : "common.audio.play"),
                )}
              >
                {isPlaying ? (
                  <Pause className="h-[18px] w-[18px]" fill="currentColor" />
                ) : (
                  <Play className="h-[18px] w-[18px]" />
                )}
              </IconButton>
              <IconButton
                onClick={onToggleSaved}
                disabled={retrying}
                pressed={entry.saved}
                label={label(
                  t(`settings.history.${entry.saved ? "unstar" : "star"}`),
                )}
              >
                <Star
                  className="h-[18px] w-[18px]"
                  fill={entry.saved ? "currentColor" : "none"}
                />
              </IconButton>
              <IconButton
                onClick={handleRetranscribe}
                disabled={retrying}
                label={label(t("settings.history.transcribeAgain"))}
              >
                <RotateCw
                  className={`h-[18px] w-[18px] ${retrying ? "animate-spin" : ""}`}
                />
              </IconButton>
              <IconButton
                onClick={handleDeleteEntry}
                disabled={retrying}
                label={label(t("settings.history.delete"))}
              >
                <Trash2 className="h-[18px] w-[18px]" />
              </IconButton>
              <Button
                variant="secondary"
                size="row"
                className="ms-1.5 min-w-22"
                disabled={retrying}
                aria-label={
                  showCopied
                    ? undefined
                    : label(
                        t(
                          `settings.history.${hasTranscription ? "copy" : "tryAgain"}`,
                        ),
                      )
                }
                onClick={hasTranscription ? handleCopyText : handleRetranscribe}
              >
                {hasTranscription
                  ? t(`settings.history.${showCopied ? "copied" : "copy"}`)
                  : t("settings.history.tryAgain")}
              </Button>
            </div>
            {seekBar && <div className="flex basis-full ps-12">{seekBar}</div>}
          </>
        )}
      </AudioPlayer>
    </div>
  );
};
