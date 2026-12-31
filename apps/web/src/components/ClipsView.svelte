<script lang="ts">
  import type { MediaItem } from "../lib/api";

  interface Props {
    items: MediaItem[];
    loading: boolean;
    onSelect: (item: MediaItem) => void;
  }

  let { items, loading, onSelect }: Props = $props();
  let activeIndex = $state(0);
  let activeClip = $derived(items[activeIndex] ?? null);

  function step(delta: number) {
    if (items.length === 0) return;
    activeIndex = Math.max(0, Math.min(items.length - 1, activeIndex + delta));
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === "j" || e.key === "ArrowDown") {
      step(1);
    } else if (e.key === "k" || e.key === "ArrowUp") {
      step(-1);
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} />

{#if loading}
  <div class="empty-state">Loading Clips feed...</div>
{:else if items.length === 0}
  <div class="empty-state">
    No short-form Clips Sources enabled yet. Install a Source Pack with <code>clips</code> mode to
    use the vertical feed.
  </div>
{:else}
  <div class="clips-shell">
    <div class="clip-stage">
      {#if activeClip}
        <div class="clip-card">
          {#if activeClip.thumbnail_url}
            <img src={activeClip.thumbnail_url} alt={activeClip.title} />
          {/if}
          <div class="clip-overlay">
            <span class="clip-source">{activeClip.key.source_id}</span>
            <h2>{activeClip.title}</h2>
            <button class="play-btn" onclick={() => onSelect(activeClip)}>Open Stream</button>
          </div>
        </div>
      {/if}
    </div>
    <div class="clip-controls">
      <button onclick={() => step(-1)} disabled={activeIndex === 0}>Prev (K)</button>
      <span>{activeIndex + 1} / {items.length}</span>
      <button onclick={() => step(1)} disabled={activeIndex >= items.length - 1}>Next (J)</button>
    </div>
  </div>
{/if}

<style>
  .clips-shell {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 14px;
  }

  .clip-stage {
    width: 100%;
    max-width: 420px;
    aspect-ratio: 9 / 16;
    max-height: 74vh;
    background: #000;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    overflow: hidden;
    position: relative;
  }

  .clip-card {
    width: 100%;
    height: 100%;
    position: relative;
  }

  .clip-card img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .clip-overlay {
    position: absolute;
    inset: auto 0 0 0;
    padding: 20px;
    background: linear-gradient(transparent, rgba(12, 8, 14, 0.92));
  }

  .clip-source {
    font-family: var(--font-display);
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--accent);
  }

  .clip-overlay h2 {
    margin: 6px 0 12px;
    font-size: 18px;
  }

  .play-btn {
    background: var(--accent);
    color: var(--accent-ink);
    border: none;
    border-radius: var(--radius-sm);
    padding: 8px 14px;
    font-weight: 600;
    cursor: pointer;
  }

  .clip-controls {
    display: flex;
    align-items: center;
    gap: 14px;
    color: var(--muted);
  }

  .clip-controls button {
    background: var(--bg-2);
    color: var(--ink);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: 6px 12px;
    cursor: pointer;
  }

  .clip-controls button:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .empty-state {
    padding: 48px 24px;
    text-align: center;
    color: var(--muted);
    border: 1px dashed var(--border);
    border-radius: var(--radius-md);
  }
</style>
