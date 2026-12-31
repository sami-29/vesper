<script lang="ts">
  import { api, type Theme } from "../lib/api";
  import VesperLogo from "./VesperLogo.svelte";

  interface Props {
    theme: Theme;
    onThemeChange: (t: Theme) => void;
    onComplete: () => void;
  }

  let { theme, onThemeChange, onComplete }: Props = $props();

  let step = $state<1 | 2 | 3>(1);
  let demoEnabled = $state(false);
  let manifestUrl = $state("");
  let busy = $state(false);
  let statusMessage = $state<string | null>(null);
  let errorMessage = $state<string | null>(null);

  async function enableDemo() {
    busy = true;
    errorMessage = null;
    try {
      await api.enableDemo();
      demoEnabled = true;
      statusMessage = "PeerTube Open Media (Demo) enabled.";
    } catch (err) {
      errorMessage = err instanceof Error ? err.message : "Failed to enable demo source";
    } finally {
      busy = false;
    }
  }

  async function installPack() {
    if (!manifestUrl.trim()) return;
    busy = true;
    errorMessage = null;
    try {
      const res = await api.installPack(manifestUrl.trim());
      statusMessage = `Installed ${res.installed_sources.length} source(s) from ${res.pack_id}.`;
      manifestUrl = "";
    } catch (err) {
      errorMessage = err instanceof Error ? err.message : "Failed to install Source Pack";
    } finally {
      busy = false;
    }
  }
</script>

<section class="onboarding">
  <div class="card">
    <div class="brand-row">
      <span class="mark"><VesperLogo size={26} />VESPER</span>
      <span class="step-pill">Step {step} of 3</span>
    </div>

    {#if step === 1}
      <h1>Private, local-first media.</h1>
      <p class="lead">
        Your library, markers, and taste graph live exclusively in an AES-256 encrypted Vault on
        this machine. Pick your visual atmosphere to begin.
      </p>

      <div class="theme-grid">
        <button
          class={["theme-btn", { active: theme === "after-dark" }]}
          onclick={() => onThemeChange("after-dark")}
        >
          <strong>After Dark</strong>
          <span>Aubergine &amp; brass</span>
        </button>
        <button
          class={["theme-btn", { active: theme === "neutral" }]}
          onclick={() => onThemeChange("neutral")}
        >
          <strong>Neutral</strong>
          <span>Slate dark</span>
        </button>
        <button
          class={["theme-btn", { active: theme === "stealth" }]}
          onclick={() => onThemeChange("stealth")}
        >
          <strong>Stealth</strong>
          <span>Warm paper light</span>
        </button>
      </div>

      <div class="actions">
        <button class="btn-primary" onclick={() => (step = 2)}>Continue</button>
      </div>
    {:else if step === 2}
      <h1>Start with an open-media Source?</h1>
      <p class="lead">
        Vesper ships completely content-neutral with zero bundled scrapers. Turn on the open-media
        PeerTube demo Source to test Watch mode immediately, or skip straight to your own Source
        Packs.
      </p>

      {#if statusMessage}
        <p class="ok-msg">{statusMessage}</p>
      {/if}
      {#if errorMessage}
        <p class="err-msg">{errorMessage}</p>
      {/if}

      <div class="actions">
        <button class="btn-secondary" onclick={() => (step = 1)}>Back</button>
        <button class="btn-primary" disabled={busy || demoEnabled} onclick={enableDemo}>
          {demoEnabled ? "Demo Enabled" : busy ? "Enabling..." : "Enable Demo Source"}
        </button>
        <button class="btn-secondary" onclick={() => (step = 3)}>
          {demoEnabled ? "Next" : "Skip"}
        </button>
      </div>
    {:else}
      <h1>Add an external Source Pack</h1>
      <p class="lead">
        Paste any signed Source Pack <code>manifest.json</code> URL to load hot-updatable plugins
        inside Vesper's sandbox. You can always add or remove packs later in Settings.
      </p>

      <div class="pack-row">
        <input
          type="url"
          placeholder="https://example.org/source-pack/manifest.json"
          bind:value={manifestUrl}
        />
        <button class="btn-secondary" disabled={busy || !manifestUrl.trim()} onclick={installPack}>
          {busy ? "Installing..." : "Install"}
        </button>
      </div>

      {#if statusMessage}
        <p class="ok-msg">{statusMessage}</p>
      {/if}
      {#if errorMessage}
        <p class="err-msg">{errorMessage}</p>
      {/if}

      <div class="actions">
        <button class="btn-secondary" onclick={() => (step = 2)}>Back</button>
        <button class="btn-primary" onclick={onComplete}>Enter Vesper</button>
      </div>
    {/if}
  </div>
</section>

<style>
  .onboarding {
    min-height: 100vh;
    display: grid;
    place-items: center;
    padding: 24px;
  }

  .card {
    width: 100%;
    max-width: 560px;
    background: var(--bg-1);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    padding: 28px;
  }

  .brand-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 18px;
  }

  .mark {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    font-family: var(--font-display);
    font-size: 22px;
    font-weight: 700;
    letter-spacing: 0.08em;
    color: var(--accent);
  }

  .step-pill {
    font-family: var(--font-display);
    font-size: 11px;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    padding: 4px 10px;
    border-radius: var(--radius-pill);
    background: var(--bg-2);
    color: var(--muted);
  }

  h1 {
    font-family: var(--font-display);
    font-size: 30px;
    font-weight: 600;
    margin: 0 0 10px;
    line-height: 1.15;
  }

  .lead {
    color: var(--ink-soft);
    margin: 0 0 22px;
  }

  .theme-grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 10px;
    margin-bottom: 24px;
  }

  .theme-btn {
    background: var(--bg-2);
    border: 1px solid var(--border);
    color: var(--ink);
    border-radius: var(--radius-md);
    padding: 14px 12px;
    text-align: left;
    cursor: pointer;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .theme-btn span {
    font-size: 12px;
    color: var(--muted);
  }

  .theme-btn.active {
    border-color: var(--accent);
    background: var(--bg-3);
  }

  .pack-row {
    display: flex;
    gap: 8px;
    margin-bottom: 16px;
  }

  input {
    flex: 1;
    height: 38px;
    padding: 0 12px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--bg-2);
    color: var(--ink);
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
    margin-top: 20px;
  }

  .btn-primary {
    background: var(--accent);
    color: var(--accent-ink);
    border: none;
    border-radius: var(--radius-sm);
    height: 36px;
    padding: 0 18px;
    font-weight: 600;
    cursor: pointer;
  }

  .btn-secondary {
    background: var(--bg-3);
    color: var(--ink);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    height: 36px;
    padding: 0 14px;
    font-weight: 600;
    cursor: pointer;
  }

  button:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }

  .ok-msg {
    color: var(--accent);
    font-size: 13px;
  }

  .err-msg {
    color: var(--danger);
    font-size: 13px;
  }
</style>
