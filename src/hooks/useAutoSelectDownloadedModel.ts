import { useEffect } from "react";
import { listen } from "@tauri-apps/api/event";
import { commands } from "@/bindings";
import { useModelStore } from "@/stores/modelStore";

/**
 * Start using a model as soon as its download finishes, so a new user can
 * dictate without a second step. Skipped while recording.
 */
export const useAutoSelectDownloadedModel = (enabled: boolean) => {
  const selectModel = useModelStore((state) => state.selectModel);

  useEffect(() => {
    if (!enabled) return;
    const unlisten = listen<string>("model-download-complete", (event) => {
      setTimeout(async () => {
        try {
          if (!(await commands.isRecording())) await selectModel(event.payload);
        } catch {
          // The user can still choose the model on the Models page.
        }
      }, 500);
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, [enabled, selectModel]);
};
