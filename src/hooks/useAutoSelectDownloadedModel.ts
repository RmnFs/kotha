import { useEffect } from "react";
import { listen } from "@tauri-apps/api/event";
import { commands } from "@/bindings";
import { useModelStore } from "@/stores/modelStore";

/**
 * Start using a model as soon as its download finishes, so a new user can
 * dictate without a second step. Skipped while recording. The Bangla models
 * are switched to by the backend, and never replace the English one.
 */
export const useAutoSelectDownloadedModel = (enabled: boolean) => {
  const selectModel = useModelStore((state) => state.selectModel);

  useEffect(() => {
    if (!enabled) return;
    const unlisten = listen<string>("model-download-complete", (event) => {
      const { banglaModels } = useModelStore.getState();
      if (banglaModels.some((model) => model.id === event.payload)) return;
      setTimeout(async () => {
        try {
          if (!(await commands.isRecording())) await selectModel(event.payload);
        } catch {
          // The user can still choose the model on the English page.
        }
      }, 500);
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, [enabled, selectModel]);
};
