<script lang="ts">
  import type { MediaItem } from "../lib/api";

  interface Props {
    items: MediaItem[];
    loading: boolean;
  }

  let { items, loading }: Props = $props();
</script>

{#if loading}
  <div class="empty-state">Loading Read mode...</div>
{:else if items.length === 0}
  <div class="empty-state">
    No Gallery or Image Sources enabled yet. Install a Source Pack with <code>read</code> mode to
    read galleries and image posts.
  </div>
{:else}
  <div class="read-grid">
    {#each items as item (`${item.key.source_id}:${item.key.item_id}`)}
      <article class="read-card">
        {#if item.thumbnail_url}
          <img src={item.thumbnail_url} alt={item.title} loading="lazy" />
        {/if}
        <div class="read-meta">
          <span class="src">{item.key.source_id}</span>
          <h3>{item.title}</h3>
        </div>
      </article>
    {/each}
  </div>
{/if}

<style>
  .read-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(210px, 1fr));
    gap: 14px;
  }

  .read-card {
    background: var(--bg-1);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    overflow: hidden;
  }

  .read-card img {
    width: 100%;
    aspect-ratio: 3 / 4;
    object-fit: cover;
    display: block;
  }

  .read-meta {
    padding: 10px;
  }

  .src {
    font-family: var(--font-display);
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--accent);
  }

  h3 {
    margin: 4px 0 0;
    font-size: 13px;
    font-weight: 500;
  }

  .empty-state {
    padding: 48px 24px;
    text-align: center;
    color: var(--muted);
    border: 1px dashed var(--border);
    border-radius: var(--radius-md);
  }
</style>
