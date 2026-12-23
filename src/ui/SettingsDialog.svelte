<script lang="ts">
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import { onMount } from "svelte";
  import { api } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import type { Provider } from "../lib/types";
  import Icon from "./Icon.svelte";

  const services: [Provider, string][] = [["deepseek", "DeepSeek"], ["openai", "OpenAI"], ["anthropic", "Claude (Anthropic)"], ["custom", "Other"], ["local", "This computer"]];
  const saved = app.settings!;
  let provider = $state<Provider>(saved.provider);
  let key = $state("");
  let custom = $state({ ...saved.custom });
  let busy = $state(false);
  let result = $state.raw<{ ok: boolean; text: string } | null>(null);
  let dialog: HTMLDialogElement;

  const hasKey = $derived(app.settings!.hasKey[provider] ?? false);
  onMount(() => dialog.showModal());

  /** Keys say which service they are for, so a pasted one picks it. */
  function pasted() {
    const k = key.trim();
    if (provider === "custom") return;
    if (k.startsWith("sk-ant-")) provider = "anthropic";
    else if (k.startsWith("sk-proj-")) provider = "openai";
  }

  async function save(e: SubmitEvent) {
    e.preventDefault();
    busy = true;
    result = null;
    try {
      await api.saveTranslation(provider, key.trim() ? key : null, custom);
      key = "";
      await app.reloadSettings();
      await api.testTranslation();
      result = { ok: true, text: provider === "local" ? "Saved" : "It works" };
    } catch (err) {
      result = { ok: false, text: String(err) };
    }
    busy = false;
  }

  async function showLog() {
    const path = await api.logPath();
    if (path) await revealItemInDir(path).catch((e) => app.fail(e));
  }
</script>

<dialog bind:this={dialog} onclose={() => (app.settingsOpen = false)}>
  <header>
    <h2>Settings</h2>
    <span class="grow"></span>
    <button type="button" class="btn icon small" onclick={() => dialog.close()} aria-label="Close" title="Close"><Icon name="close" /></button>
  </header>
  <form onsubmit={save}>
    <fieldset>
      <legend>Translate with</legend>
      {#each services as [id, name] (id)}
        <label class={["card", { chosen: provider === id }]}>
          <input type="radio" bind:group={provider} value={id} onchange={() => (result = null)} /><span class="grow">{name}</span>
          {#if id === "local" && !app.settings!.localReady}<span class="fact">5.1 GB</span>{:else if app.settings!.hasKey[id]}<Icon name="check" />{/if}
        </label>
      {/each}
    </fieldset>

    {#if provider === "custom"}
      <label class="stack"><span>Address</span><input class="field" bind:value={custom.baseUrl} placeholder="http://localhost:1234/v1" spellcheck="false" /></label>
      <label class="stack"><span>Model</span><input class="field" bind:value={custom.model} spellcheck="false" /></label>
      <div class="formats" role="radiogroup" aria-label="Format">
        <label class="check"><input type="radio" bind:group={custom.anthropic} value={false} />OpenAI format</label>
        <label class="check"><input type="radio" bind:group={custom.anthropic} value={true} />Anthropic format</label>
      </div>
    {/if}
    {#if provider !== "local"}
      <label class="stack"><span>API key</span><input class="field" type="password" autocomplete="off" bind:value={key} oninput={pasted} placeholder={hasKey ? "••••••••••••••••" : ""} /></label>
    {/if}

    <div class="save">
      {#if result}<span class={["result", { ok: result.ok }]} role="status">{result.text}</span>{/if}
      <button class="btn primary" disabled={busy || (!hasKey && !key.trim() && provider !== "custom" && provider !== "local")}>{busy ? "Checking" : "Save"}</button>
    </div>
  </form>
  <footer>
    <span>Version {app.settings!.version}</span>
    <span class="grow"></span>
    <button type="button" class="btn small" onclick={showLog}>Show log file</button>
  </footer>
</dialog>

<style>
  dialog { width: 460px; }
  form { display: grid; gap: 14px; padding: 16px; }
  fieldset { border: 0; padding: 0; margin: 0; display: grid; gap: 6px; }
  legend, .stack span { font-size: 12px; font-weight: 600; color: var(--ink-3); }
  legend { padding: 0; margin-bottom: 8px; }
  .card { display: flex; align-items: center; gap: 12px; height: 40px; padding: 0 12px; border-radius: 5px; background: var(--well); border: 1px solid var(--line); font-weight: 600; }
  .card:hover { border-color: var(--btn-line); }
  .card.chosen { background: var(--selected); border-color: var(--violet); }
  .card :global(svg) { color: var(--violet); }
  .fact { padding: 1px 8px; border: 1px solid var(--line); border-radius: 3px; font-size: 12px; color: var(--ink-2); }
  .formats { display: flex; gap: 20px; }
  .save { display: flex; align-items: center; justify-content: end; gap: 14px; }
  .result { flex: 1; color: var(--warning); font-weight: 600; user-select: text; overflow-wrap: anywhere; }
  .result.ok { color: var(--ink); }
  footer { display: flex; align-items: center; height: 42px; padding: 0 8px 0 16px; background: var(--head); border-top: 1px solid var(--line); font-size: 12px; color: var(--ink-2); }
</style>
