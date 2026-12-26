import { create } from "zustand";
import { commands, events, type UpdateState } from "@/bindings";

interface UpdateStore {
  update: UpdateState | null;
  /** Follow the updates that Rust runs. Call it once, when the app opens. */
  watch: () => () => void;
}

export const useUpdateStore = create<UpdateStore>((set) => ({
  update: null,
  watch: () => {
    let heard = false;
    const unlisten = events.updateState.listen((event) => {
      heard = true;
      set({ update: event.payload });
    });
    unlisten
      .then(() => commands.getUpdateState())
      .then((update) => {
        // An event that came in meanwhile is newer.
        if (!heard) set({ update });
      })
      .catch((error) => console.error("Failed to follow updates:", error));
    return () => void unlisten.then((stop) => stop());
  },
}));
