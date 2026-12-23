// What the app calls the ways of translating.
import type { LocalModel, Provider, Settings } from "./types";

export const SERVICES: readonly [Provider, string][] = [["deepseek", "DeepSeek"], ["openai", "OpenAI"], ["anthropic", "Claude (Anthropic)"], ["custom", "Other"], ["local", "This computer"]];

/** Id, name, size of the download, and the memory it needs when that is more than most PCs have. */
export const LOCAL_MODELS: readonly [LocalModel, string, string, string?][] = [
  ["hy-mt3-small", "Hy-MT3 7B", "5.1 GB"], ["gemma4", "Gemma 4 12B", "6.7 GB"], ["hy-mt3-large", "Hy-MT3 30B", "19.5 GB", "32 GB RAM"],
];

/** Which translator is in use and where it runs. */
export function translatorOf(s: Settings): string {
  if (s.provider === "local") return `${LOCAL_MODELS.find(([id]) => id === s.local)![1]}, this computer`;
  if (s.provider === "custom") {
    if (!URL.canParse(s.custom.baseUrl)) return "not set up";
    const { hostname } = new URL(s.custom.baseUrl);
    const here = ["localhost", "127.0.0.1", "[::1]"].includes(hostname);
    return `${s.custom.model || "Other"}, ${here ? "this computer" : hostname}`;
  }
  const name = SERVICES.find(([id]) => id === s.provider)![1];
  return `${name}, ${s.hasKey[s.provider] ? "online" : "no key"}`;
}
