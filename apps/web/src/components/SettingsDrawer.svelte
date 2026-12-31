<script lang="ts">
  import QRCode from "qrcode";
  import {
    api,
    API_BASE,
    type PairedDeviceSummary,
    type PairingChallenge,
    type Theme
  } from "../lib/api";

  interface Props {
    open: boolean;
    theme: Theme;
    onThemeChange: (t: Theme) => void;
    onSourcesChanged: () => void;
    onClose: () => void;
  }

  let { open, theme, onThemeChange, onSourcesChanged, onClose }: Props = $props();

  let manifestUrl = $state("");
  let backupPassphrase = $state("");
  let restorePassphrase = $state("");
  let restoreFile = $state<File | null>(null);
  let pairing = $state<PairingChallenge | null>(null);
  let qrSvg = $state<string | null>(null);
  let devices = $state<PairedDeviceSummary[]>([]);
  let notice = $state<string | null>(null);
  let error = $state<string | null>(null);
  let busy = $state(false);

  $effect(() => {
    if (open) {
      api
        .listCompanionDevices()
        .then((list) => (devices = list))
        .catch(() => {});
    }
  });

  async function installPack() {
    if (!manifestUrl.trim()) return;
    busy = true;
    error = null;
    notice = null;
    try {
      const res = await api.installPack(manifestUrl.trim());
      notice = `Installed ${res.installed_sources.length} source(s) from ${res.pack_id}.`;
      manifestUrl = "";
      onSourcesChanged();
    } catch (e) {
      error = e instanceof Error ? e.message : "Install failed";
    } finally {
      busy = false;
    }
  }

  async function generatePairCode() {
    busy = true;
    error = null;
    qrSvg = null;
    try {
      const challenge = await api.issuePairingCode();
      pairing = challenge;
      const pairOrigin = API_BASE || window.location.origin;
      const pairUrl = `${pairOrigin}/?pair=${encodeURIComponent(challenge.code)}`;
      qrSvg = await QRCode.toString(pairUrl, {
        type: "svg",
        margin: 1,
        width: 180,
        color: { dark: "#efe6d6", light: "#140f18" }
      });
    } catch (e) {
      error = e instanceof Error ? e.message : "Could not generate pairing code";
    } finally {
      busy = false;
    }
  }

  async function revoke(id: string) {
    try {
      await api.revokeCompanionDevice(id);
      devices = await api.listCompanionDevices();
    } catch (e) {
      error = e instanceof Error ? e.message : "Revoke failed";
    }
  }

  async function downloadBackup() {
    if (backupPassphrase.trim().length < 8) {
      error = "Backup passphrase must be at least 8 characters.";
      return;
    }
    busy = true;
    error = null;
    notice = null;
    try {
      const blob = await api.exportEncryptedBackup(backupPassphrase);
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = "vesper-backup.vault";
      a.click();
      URL.revokeObjectURL(url);
      backupPassphrase = "";
      notice = "Encrypted AES-256-GCM Vault backup downloaded.";
    } catch (e) {
      error = e instanceof Error ? e.message : "Backup failed";
    } finally {
      busy = false;
    }
  }

  async function runRestore() {
    if (!restoreFile || !restorePassphrase.trim()) return;
    busy = true;
    error = null;
    notice = null;
    try {
      await api.restoreEncryptedBackup(restoreFile, restorePassphrase);
      restorePassphrase = "";
      restoreFile = null;
      notice = "Encrypted Vault restored successfully.";
      onSourcesChanged();
    } catch (e) {
      error = e instanceof Error ? e.message : "Restore failed";
    } finally {
      busy = false;
    }
  }
</script>

{#if open}
  <div class="backdrop" role="dialog" aria-modal="true" aria-label="Vesper Settings">
    <div class="drawer">
      <header>
        <h2>Settings</h2>
        <button class="btn-secondary" onclick={onClose}>Close</button>
      </header>

      {#if notice}<p class="ok">{notice}</p>{/if}
      {#if error}<p class="err">{error}</p>{/if}

      <section class="block">
        <h3>Appearance</h3>
        <div class="row">
          <button
            class={["btn-secondary", { active: theme === "after-dark" }]}
            onclick={() => onThemeChange("after-dark")}
          >
            After Dark
          </button>
          <button
            class={["btn-secondary", { active: theme === "neutral" }]}
            onclick={() => onThemeChange("neutral")}
          >
            Neutral
          </button>
          <button
            class={["btn-secondary", { active: theme === "stealth" }]}
            onclick={() => onThemeChange("stealth")}
          >
            Stealth
          </button>
        </div>
      </section>

      <section class="block">
        <h3>Source Packs</h3>
        <div class="row">
          <input
            type="url"
            placeholder="https://example.org/source-pack/manifest.json"
            bind:value={manifestUrl}
          />
          <button class="btn-primary" disabled={busy || !manifestUrl.trim()} onclick={installPack}>
            Install
          </button>
        </div>
      </section>

      <section class="block">
        <h3>LAN / PWA Companion</h3>
        <p class="hint">
          Scan with your phone on the same LAN or Tailscale network to pair via a single-use
          60-second token.
        </p>
        <button class="btn-primary" disabled={busy} onclick={generatePairCode}>
          Generate Pair QR
        </button>

        {#if pairing}
          <div class="pair-box">
            {#if qrSvg}
              <div class="qr-wrap">{@html qrSvg}</div>
            {/if}
            <span class="pair-label">Single-use pairing code (expires in 60s):</span>
            <code>{pairing.code}</code>
          </div>
        {/if}

        {#if devices.length > 0}
          <ul class="dev-list">
            {#each devices as dev (dev.device_id)}
              <li>
                <div>
                  <strong>{dev.label}</strong>
                  <span class="dev-meta">{dev.revoked ? "Revoked" : "Active"}</span>
                </div>
                {#if !dev.revoked}
                  <button class="btn-secondary" onclick={() => revoke(dev.device_id)}>
                    Revoke
                  </button>
                {/if}
              </li>
            {/each}
          </ul>
        {/if}
      </section>

      <section class="block">
        <h3>Encrypted Vault Backup &amp; Restore</h3>
        <p class="hint">
          Export or restore your entire Vault (Creators, Markers, History, Taste Graph) as an
          AES-256-GCM encrypted <code>.vault</code> file.
        </p>
        <div class="row">
          <input
            type="password"
            placeholder="Export passphrase (8+ chars)"
            bind:value={backupPassphrase}
          />
          <button class="btn-primary" disabled={busy} onclick={downloadBackup}>Export</button>
        </div>

        <div class="restore-stack">
          <input
            type="file"
            accept=".vault"
            onchange={(e) => {
              const input = e.currentTarget as HTMLInputElement;
              restoreFile = input.files?.[0] ?? null;
            }}
          />
          <div class="row">
            <input
              type="password"
              placeholder="Restore passphrase"
              bind:value={restorePassphrase}
            />
            <button
              class="btn-secondary"
              disabled={busy || !restoreFile || !restorePassphrase.trim()}
              onclick={runRestore}
            >
              Restore
            </button>
          </div>
        </div>
      </section>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgba(12, 8, 14, 0.72);
    z-index: 1000;
    display: flex;
    justify-content: flex-end;
  }

  .drawer {
    width: 100%;
    max-width: 460px;
    height: 100%;
    background: var(--bg-1);
    border-left: 1px solid var(--border);
    padding: 22px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 18px;
  }

  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  h2 {
    margin: 0;
    font-family: var(--font-display);
    font-size: 24px;
  }

  h3 {
    margin: 0 0 8px;
    font-family: var(--font-display);
    font-size: 16px;
    color: var(--accent);
    letter-spacing: 0.04em;
    text-transform: uppercase;
  }

  .block {
    padding-top: 14px;
    border-top: 1px solid var(--border);
  }

  .hint {
    margin: 0 0 10px;
    font-size: 12px;
    color: var(--muted);
  }

  .row {
    display: flex;
    gap: 8px;
  }

  .restore-stack {
    margin-top: 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  input {
    flex: 1;
    height: 34px;
    padding: 0 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--bg-2);
    color: var(--ink);
  }

  .btn-primary {
    background: var(--accent);
    color: var(--accent-ink);
    border: none;
    border-radius: var(--radius-sm);
    height: 34px;
    padding: 0 14px;
    font-weight: 700;
    cursor: pointer;
  }

  .btn-secondary {
    background: var(--bg-2);
    color: var(--ink);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    height: 34px;
    padding: 0 12px;
    font-weight: 600;
    cursor: pointer;
  }

  .btn-secondary.active {
    border-color: var(--accent);
    color: var(--accent);
  }

  .pair-box {
    margin-top: 10px;
    padding: 12px;
    background: var(--bg-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
  }

  .qr-wrap {
    width: 180px;
    height: 180px;
    border-radius: 8px;
    overflow: hidden;
  }

  .pair-label {
    font-size: 11px;
    color: var(--muted);
  }

  .pair-box code {
    font-size: 11px;
    word-break: break-all;
    color: var(--accent);
  }

  .dev-list {
    list-style: none;
    padding: 0;
    margin: 12px 0 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .dev-list li {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 8px 10px;
    background: var(--bg-2);
    border-radius: var(--radius-sm);
  }

  .dev-meta {
    display: block;
    font-size: 11px;
    color: var(--muted);
  }

  .ok {
    color: var(--accent);
    margin: 0;
    font-size: 13px;
  }

  .err {
    color: var(--danger);
    margin: 0;
    font-size: 13px;
  }
</style>
