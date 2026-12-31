<script lang="ts">
  import { formatDuration, type ItemCluster, type MediaItem } from "../lib/api";

  interface Props {
    clusters: ItemCluster[];
    loading: boolean;
    followedCreators: string[];
    onSelect: (item: MediaItem) => void;
    onEnqueue: (item: MediaItem) => void;
    onToggleFollow: (creator: string, sourceId: string) => void;
  }

  let { clusters, loading, followedCreators, onSelect, onEnqueue, onToggleFollow }: Props = $props();

  function isFollowed(name: string): boolean {
    const norm = name.trim().toLowerCase();
    return followedCreators.some((c) => c.trim().toLowerCase() === norm);
  }
</script>

{#if loading}
  <div class="empty-state">Loading Watch feed...</div>
{:else if clusters.length === 0}
  <div class="empty-state">
    No Videos match right now. Enable a Source, clear your tag filter, or add a Source Pack.
  </div>
{:else}
  <div class="watch-grid">
    {#each clusters as cluster (`${cluster.primary.key.source_id}:${cluster.primary.key.item_id}`)}
      <article class="media-card">
        <button class="card-hit" onclick={() => onSelect(cluster.primary)}>
          <div class="thumb-wrap">
            {#if cluster.primary.thumbnail_url}
              <img src={cluster.primary.thumbnail_url} alt={cluster.primary.title} loading="lazy" />
            {:else}
              <div class="thumb-fallback">NO STILL</div>
            {/if}
            {#if cluster.alternates.length > 0}
              <span class="dup-badge">{cluster.alternates.length + 1} Sources</span>
            {/if}
            {#if cluster.primary.duration_sec}
              <span class="duration-pill">{formatDuration(cluster.primary.duration_sec)}</span>
            {/if}
          </div>
          <div class="card-body">
            <div class="card-meta">
              <span class="source-dot">{cluster.primary.key.source_id}</span>
              {#if cluster.taste_score > 0}
                <span class="affinity-badge">For You</span>
              {/if}
            </div>
            <h3>{cluster.primary.title}</h3>
          </div>
        </button>

        {#if cluster.alternates.length > 0}
          <div class="alt-sources">
            <span class="alt-label">Switch:</span>
            {#each cluster.alternates as alt (`${alt.key.source_id}:${alt.key.item_id}`)}
              <button class="alt-btn" onclick={() => onSelect(alt)}>
                {alt.key.source_id}
              </button>
            {/each}
          </div>
        {/if}

        <div class="card-foot">
          {#if cluster.primary.creators.length > 0}
            <button
              class={["follow-btn", { following: isFollowed(cluster.primary.creators[0]) }]}
              onclick={() =>
                onToggleFollow(cluster.primary.creators[0], cluster.primary.key.source_id)}
            >
              {isFollowed(cluster.primary.creators[0]) ? "Following" : "+ Follow"}
              {cluster.primary.creators[0]}
            </button>
          {:else}
            <span></span>
          {/if}
          <button class="queue-btn" onclick={() => onEnqueue(cluster.primary)}>+ Queue</button>
        </div>
      </article>
    {/each}
  </div>
{/if}

<style>
  .watch-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
    gap: 14px;
  }

  .media-card {
    background: var(--bg-1);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 10px;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    gap: 8px;
    transition: border-color 140ms ease, transform 140ms ease;
  }

  .media-card:hover {
    border-color: var(--accent);
    transform: translateY(-1px);
  }

  .card-hit {
    background: transparent;
    border: none;
    padding: 0;
    color: inherit;
    text-align: left;
    cursor: pointer;
    width: 100%;
  }

  .thumb-wrap {
    position: relative;
    aspect-ratio: 16 / 9;
    background: var(--bg-2);
    border-radius: var(--radius-sm);
    overflow: hidden;
    margin-bottom: 10px;
  }

  .thumb-wrap img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .thumb-fallback {
    height: 100%;
    display: grid;
    place-items: center;
    font-family: var(--font-display);
    font-size: 11px;
    letter-spacing: 0.08em;
    color: var(--muted);
  }

  .dup-badge {
    position: absolute;
    left: 6px;
    top: 6px;
    background: var(--accent);
    color: var(--accent-ink);
    font-family: var(--font-display);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.05em;
    padding: 2px 7px;
    border-radius: 4px;
  }

  .duration-pill {
    position: absolute;
    right: 6px;
    bottom: 6px;
    background: rgba(12, 8, 14, 0.85);
    color: var(--accent);
    font-size: 11px;
    font-weight: 600;
    padding: 2px 6px;
    border-radius: 4px;
  }

  .card-meta {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    font-size: 11px;
    color: var(--muted);
    margin-bottom: 4px;
  }

  .source-dot {
    font-family: var(--font-display);
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--accent);
  }

  .affinity-badge {
    font-family: var(--font-display);
    font-size: 10px;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    padding: 1px 6px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--accent);
    color: var(--accent);
  }

  .card-body h3 {
    margin: 0;
    font-size: 14px;
    font-weight: 500;
    line-height: 1.3;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .alt-sources {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px;
    font-size: 11px;
  }

  .alt-label {
    color: var(--muted);
  }

  .alt-btn {
    background: var(--bg-2);
    color: var(--ink-soft);
    border: 1px solid var(--border);
    border-radius: 4px;
    padding: 2px 6px;
    font-size: 10px;
    cursor: pointer;
  }

  .card-foot {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 6px;
  }

  .follow-btn,
  .queue-btn {
    background: var(--bg-2);
    color: var(--ink-soft);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: 4px 8px;
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
    max-width: 170px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .follow-btn.following {
    border-color: var(--accent);
    color: var(--accent);
  }

  .queue-btn:hover,
  .follow-btn:hover {
    border-color: var(--accent);
    color: var(--accent);
  }

  .empty-state {
    padding: 48px 24px;
    text-align: center;
    color: var(--muted);
    border: 1px dashed var(--border);
    border-radius: var(--radius-md);
  }
</style>
