/** An online service that can take part in English or Bangla. */
export type ServiceId = "openai" | "deepgram" | "gemini";

/** Services that turn speech into text, for Bangla and English. */
export const HEARING_SERVICES = ["openai", "deepgram"] as const;

/** Services that write Bangla in English letters. */
export const LETTER_SERVICES = ["openai", "gemini"] as const;

/** Where people make a key for each service. */
export const KEY_PAGES: Record<ServiceId, string> = {
  openai: "https://platform.openai.com/api-keys",
  deepgram: "https://console.deepgram.com/",
  gemini: "https://aistudio.google.com/apikey",
};
