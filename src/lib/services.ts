// What the app calls the ways of translating.
import type { Provider, Settings } from "./types";

export const SERVICES: readonly [Provider, string][] = [["deepseek", "DeepSeek"], ["openai", "OpenAI"], ["anthropic", "Claude (Anthropic)"], ["custom", "Other"], ["local", "This computer"]];

/** Which translator is in use and where it runs. */
export function translatorOf(s: Settings): string {
  if (s.provider === "local") return "Hy-MT3, this computer";
  if (s.provider === "custom") {
    if (!URL.canParse(s.custom.baseUrl)) return "not set up";
    const { hostname } = new URL(s.custom.baseUrl);
    const here = ["localhost", "127.0.0.1", "[::1]"].includes(hostname);
    return `${s.custom.model || "Other"}, ${here ? "this computer" : hostname}`;
  }
  const name = SERVICES.find(([id]) => id === s.provider)![1];
  return `${name}, ${s.hasKey[s.provider] ? "online" : "no key"}`;
}
