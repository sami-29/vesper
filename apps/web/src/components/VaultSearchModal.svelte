<script lang="ts">
  import { api, formatDuration, type Marker, type MediaItem } from "../lib/api";

  interface Props {
    open: boolean;
    onClose: () => void;
    onSelectItem: (item: MediaItem) => void;
  }

  let { open, onClose, onSelectItem }: Props = $props();

  let query = $state("");
  let items = $state<MediaItem[]>([]);
  let markers = $state<Marker[]>([]);
  let searching = $state(false);
  let inputEl = $state<HTMLInputElement | null>(null);

  $effect(() => {
    if (open && inputEl) {
      inputEl.focus();
    }
  });

  async function runSearch() {
    const q = query.trim();
    if (!q) {
      items = [];
      markers = [];
      return;
    }
    searching = true;
    try {
      const res = await api.vaultSearch(q);
      items = res.items;
      markers = res.markers;
    } catch {
      items = [];
      markers = [];
    } finally {
      searching = false;
    }
  }

  function openMarkerItem(m: Marker) {
    const match = items.find(
      (i) => i.key.source_id === m.item_key.source_id && i.key.item_id === m.item_key.item_id
    );
    onSelectItem(
      match ?? {
        key: m.item_key,
        mode: "watch",
        title: m.label,
        duration_sec: null,
        thumbnail_url: null,
        creators: [],
        tags: m.tags
      }
    );
    onClose();
  }
</script>

{#if open}
  <div
    class="palette-backdrop"
    role="dialog"
    aria-modal="true"
    aria-label="Search encrypted Vault"
  >
    <div class="palette">
      <div class="palette-head">
        <input
          bind:this={inputEl}
          type="search"
          placeholder="Search local Vault items & saved Markers..."
          bind:value={query}
          oninput={runSearch}
        />
        <button class="esc-btn" onclick={onClose}>Esc</button>
      </div>

      <div class="palette-body">
        {#if searching}
          <p class="muted">Searching encrypted Vault...</p>
        {:else if !query.trim()}
          <p class="muted">Type any keyword to search your local Vault &amp; Markers (FTS5).</p>
        {:else if items.length === 0 && markers.length === 0}
          <p class="muted">No matching items or markers in your Vault.</p>
        {:else}
          {#if markers.length > 0}
            <div class="group">
              <h4>Markers &amp; A–B Loops ({markers.length})</h4>
              {#each markers as m (m.id)}
                <button class="hit" onclick={() => openMarkerItem(m)}>
                  <span class="badge">
                    {formatDuration(Math.floor(m.start_sec))}{m.end_sec !== null
                      ? `–${formatDuration(Math.floor(m.end_sec))}`
                      : ""}
                  </span>
                  <span class="label">{m.label}</span>
                  <span class="src">{m.item_key.source_id}</span>
                </button>
              {/each}
            </div>
          {/if}

          {#if items.length > 0}
            <div class="group">
              <h4>Indexed Videos ({items.length})</h4>
              {#each items as item (`${item.key.source_id}:${item.key.item_id}`)}
                <button
                  class="hit"
                  onclick={() => {
                    onSelectItem(item);
                    onClose();
                  }}
                >
                  <span class="badge">{item.key.source_id}</span>
                  <span class="label">{item.title}</span>
                  {#if item.duration_sec}
                    <span class="src">{formatDuration(item.duration_sec)}</span>
                  {/if}
                </button>
              {/each}
            </div>
          {/if}
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .palette-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(12, 8, 14, 0.72);
    z-index: 1100;
    display: flex;
    justify-content: center;
    align-items: flex-start;
    padding: 80px 16px 24px;
  }

  .palette {
    width: 100%;
    max-width: 600px;
    background: var(--bg-1);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    overflow: hidden;
    box-shadow: 0 24px 64px rgba(0, 0, 0, 0.6);
  }

  .palette-head {
    display: flex;
    gap: 8px;
    padding: 12px;
    border-bottom: 1px solid var(--border);
  }

  .palette-head input {
    flex: 1;
    height: 36px;
    padding: 0 12px;
    background: var(--bg-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    color: var(--ink);
  }

  .esc-btn {
    background: var(--bg-2);
    color: var(--muted);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: 0 10px;
    font-size: 12px;
    cursor: pointer;
  }

  .palette-body {
    max-height: 60vh;
    overflow-y: auto;
    padding: 12px;
  }

  .muted {
    color: var(--muted);
    margin: 12px 4px;
    font-size: 13px;
  }

  .group {
    margin-bottom: 14px;
  }

  .group h4 {
    margin: 0 0 6px;
    font-family: var(--font-display);
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--accent);
  }

  .hit {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    background: transparent;
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
    color: var(--ink);
    text-align: left;
    cursor: pointer;
  }

  .hit:hover {
    background: var(--bg-2);
    border-color: var(--border);
  }

  .badge {
    font-family: var(--font-display);
    font-size: 11px;
    color: var(--accent);
    background: var(--bg-2);
    padding: 2px 6px;
    border-radius: 4px;
    white-space: nowrap;
  }

  .label {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .src {
    font-size: 11px;
    color: var(--muted);
  }
</style>
