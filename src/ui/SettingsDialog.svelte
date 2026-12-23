<script lang="ts">
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import { onMount } from "svelte";
  import { api } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import type { Provider } from "../lib/types";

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
      result = { ok: true, text: provider === "local" ? "Saved. You can make subtitles now." : "It works. You can make subtitles now." };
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
  <form onsubmit={save}>
    <header>
      <h2>Settings</h2>
      <span class="grow"></span>
      <button type="button" class="btn bare" onclick={() => dialog.close()}>Close</button>
    </header>

    <p class="quiet">Translate with a key from an online service, which charges your account for what you use, or with a free model on this computer.</p>
    <fieldset>
      <legend class="eyebrow">Translate with</legend>
      {#each services as [id, name] (id)}
        <label class="check"><input type="radio" bind:group={provider} value={id} onchange={() => (result = null)} />{name}</label>
      {/each}
    </fieldset>

    {#if provider === "custom"}
      <label class="stack"><span class="eyebrow">Address</span><input class="field mono" bind:value={custom.baseUrl} placeholder="http://localhost:1234/v1" /></label>
      <label class="stack"><span class="eyebrow">Model name</span><input class="field mono" bind:value={custom.model} /></label>
      <fieldset>
        <legend class="eyebrow">Format</legend>
        <label class="check"><input type="radio" bind:group={custom.anthropic} value={false} />OpenAI</label>
        <label class="check"><input type="radio" bind:group={custom.anthropic} value={true} />Anthropic</label>
      </fieldset>
    {/if}
    {#if provider === "local"}
      <p class="quiet">
        Nothing to pay and no key needed. It works best with a graphics card that has 8 GB of memory; without one it is slow.
        {#if !app.settings!.localReady}The model (5.1 GB) downloads the first time you make subtitles.{/if}
      </p>
    {:else}
      <label class="stack">
        <span class="eyebrow">API key{provider === "custom" ? " (if it needs one)" : ""}</span>
        <input class="field mono" type="password" autocomplete="off" bind:value={key} oninput={pasted} placeholder={hasKey ? "A key is saved. Type to replace it." : "Paste your key"} />
        <span class="quiet">Kept only on this computer, in the app's settings file.</span>
      </label>
    {/if}

    <div class="row">
      <button class="btn primary" disabled={busy || (!hasKey && !key.trim() && provider !== "custom" && provider !== "local")}>{busy ? "Checking" : provider === "local" ? "Save" : "Save and check"}</button>
      {#if result}<span class={["result", { ok: result.ok }]} role="status">{result.text}</span>{/if}
    </div>

    <footer class="quiet">
      <span>Version {app.settings!.version}</span>
      <span class="grow"></span>
      <button type="button" class="btn" onclick={showLog}>Show log file</button>
    </footer>
  </form>
</dialog>

<style>
  dialog { width: 520px; padding: 0; border: 1px solid var(--ink); background: var(--surface); color: var(--ink); }
  dialog::backdrop { background: rgb(13 9 24 / 0.55); }
  form { display: grid; gap: 18px; padding: 24px; }
  header, footer, .row { display: flex; align-items: center; gap: 12px; }
  footer { border-top: 1px solid var(--hair); padding-top: 16px; }
  h2 { font-size: 18px; }
  fieldset { border: 0; padding: 0; margin: 0; display: flex; flex-wrap: wrap; gap: 8px 20px; }
  legend { padding: 0; margin-bottom: 8px; }
  .result { color: var(--orange-ink); user-select: text; overflow-wrap: anywhere; }
  .result.ok { color: var(--aqua-ink); }
</style>
