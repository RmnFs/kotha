import type { ModelInfo } from "@/bindings";
import { useModelStore } from "@/stores/modelStore";

// The catalog model behind each plain choice. One that leaves the catalog is
// not offered here any more; the rest of the page keeps working.
const STYLES = {
  quick: "handy-computer/canary-180m-flash-gguf",
  live: "handy-computer/parakeet-unified-en-0.6b-gguf",
  accurate: "handy-computer/cohere-transcribe-03-2026-gguf",
};

export interface EnglishStyle {
  style: string;
  model: ModelInfo;
}

/** Quick, Live and Most accurate, with the model that each of them uses. */
export const useEnglishStyles = (): EnglishStyle[] => {
  const models = useModelStore((state) => state.models);
  return Object.entries(STYLES).flatMap(([style, repo]) => {
    // `is_recommended` is only true for the file Kotha downloads by default.
    const model = models.find(
      ({ id, is_recommended }) => is_recommended && id.startsWith(`${repo}/`),
    );
    return model ? [{ style, model }] : [];
  });
};
