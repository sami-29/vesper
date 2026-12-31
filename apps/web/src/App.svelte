<script lang="ts">
  import { onMount } from "svelte";
  import {
    api,
    type ItemCluster,
    type MediaItem,
    type Mode,
    type ResolvedStream,
    type SourceSummary,
    type Theme
  } from "./lib/api";
  import Onboarding from "./components/Onboarding.svelte";
  import WatchView from "./components/WatchView.svelte";
  import ClipsView from "./components/ClipsView.svelte";
  import ReadView from "./components/ReadView.svelte";
  import PowerPlayer from "./components/PowerPlayer.svelte";
  import PanicCover from "./components/PanicCover.svelte";
  import SettingsDrawer from "./components/SettingsDrawer.svelte";
  import VaultSearchModal from "./components/VaultSearchModal.svelte";
  import VesperLogo from "./components/VesperLogo.svelte";

  let theme = $state<Theme>("after-dark");
  let mode = $state<Mode>("watch");
  let onboarded = $state(false);
  let sources = $state<SourceSummary[]>([]);
  let activeSource = $state<string | undefined>(undefined);
  let items = $state<MediaItem[]>([]);
  let clusters = $state<ItemCluster[]>([]);
  let followedCreators = $state<string[]>([]);
  let sortMode = $state<"default" | "for_you">("for_you");
  let tagFilter = $state("");
  let query = $state("");
  let loading = $state(false);
  let error = $state<string | null>(null);

  let selectedItem = $state<MediaItem | null>(null);
  let resolved = $state<ResolvedStream | null>(null);
  let resolving = $state(false);
  let playerMinimized = $state(false);
  let queue = $state<MediaItem[]>([]);

  let panicActive = $state(false);
  let settingsOpen = $state(false);
  let vaultSearchOpen = $state(false);
  let lastEscMs = 0;

  function applyTheme(next: Theme) {
    theme = next;
    document.documentElement.setAttribute("data-theme", next);
  }

  async function refreshSourcesAndFeed() {
    loading = true;
    error = null;
    try {
      const [srcList, creators] = await Promise.all([api.sources(), api.listFollowedCreators()]);
      sources = srcList;
      followedCreators = creators.map((c) => c.display_name);
      const res = query.trim()
        ? await api.search(mode, query.trim(), { sort: sortMode, filter: tagFilter })
        : await api.browse(mode, { source: activeSource, sort: sortMode, filter: tagFilter });
      items = res.items;
      clusters = res.clusters;
    } catch (err) {
      error = err instanceof Error ? err.message : "Unable to reach local Vesper server";
    } finally {
      loading = false;
    }
  }

  async function switchMode(next: Mode) {
    mode = next;
    activeSource = undefined;
    if (selectedItem && next !== "watch") {
      playerMinimized = true;
    }
    await refreshSourcesAndFeed();
  }

  async function selectItem(item: MediaItem) {
    selectedItem = item;
    playerMinimized = false;
    resolved = null;
    resolving = true;
    try {
      resolved = await api.resolveStream(item.key.source_id, item.key.item_id);
    } catch (err) {
      error = err instanceof Error ? err.message : "Stream resolution failed";
    } finally {
      resolving = false;
    }
  }

  function enqueueItem(item: MediaItem) {
    const key = `${item.key.source_id}:${item.key.item_id}`;
    if (!queue.some((q) => `${q.key.source_id}:${q.key.item_id}` === key)) {
      queue = [...queue, item];
    }
  }

  function playNextQueued() {
    if (queue.length === 0) return;
    const [next, ...rest] = queue;
    queue = rest;
    selectItem(next);
  }

  function removeQueued(idx: number) {
    queue = queue.filter((_, i) => i !== idx);
  }

  async function toggleFollowCreator(creator: string, sourceId: string) {
    const currentlyFollowed = followedCreators.some(
      (c) => c.trim().toLowerCase() === creator.trim().toLowerCase()
    );
    try {
      await api.followCreator(creator, sourceId, !currentlyFollowed);
      await refreshSourcesAndFeed();
    } catch {
      // Ignore transient error.
    }
  }

  function triggerPanic() {
    panicActive = true;
    document.querySelectorAll("video, audio").forEach((el) => {
      (el as HTMLMediaElement).pause();
    });
  }

  function onGlobalKeydown(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
      e.preventDefault();
      vaultSearchOpen = !vaultSearchOpen;
      return;
    }
    if (e.key === "Escape") {
      if (vaultSearchOpen) {
        vaultSearchOpen = false;
        return;
      }
      const now = Date.now();
      if (now - lastEscMs < 400) {
        triggerPanic();
      }
      lastEscMs = now;
    }
  }

  onMount(async () => {
    try {
      const h = await api.health();
      if (h.sources_count > 0) {
        onboarded = true;
        await refreshSourcesAndFeed();
      }
    } catch {
      // Server may be starting up; show onboarding shell cleanly.
    }
  });
</script>

<svelte:window onkeydown={onGlobalKeydown} />

<PanicCover active={panicActive} onResume={() => (panicActive = false)} />

<SettingsDrawer
  open={settingsOpen}
  {theme}
  onThemeChange={applyTheme}
  onSourcesChanged={refreshSourcesAndFeed}
  onClose={() => (settingsOpen = false)}
/>

<VaultSearchModal
  open={vaultSearchOpen}
  onClose={() => (vaultSearchOpen = false)}
  onSelectItem={selectItem}
/>

{#if !onboarded}
  <Onboarding
    {theme}
    onThemeChange={applyTheme}
    onComplete={() => {
      onboarded = true;
      refreshSourcesAndFeed();
    }}
  />
{:else}
  <div class="shell">
    <header class="topbar">
      <div class="brand">
        <span class="mark"><VesperLogo size={24} />VESPER</span>
        <nav class="modes" aria-label="Media modes">
          <button class={{ active: mode === "watch" }} onclick={() => switchMode("watch")}>
            Watch
          </button>
          <button class={{ active: mode === "clips" }} onclick={() => switchMode("clips")}>
            Clips
          </button>
          <button class={{ active: mode === "read" }} onclick={() => switchMode("read")}>
            Read
          </button>
        </nav>
      </div>

      <form
        class="search-form"
        onsubmit={(e) => {
          e.preventDefault();
          refreshSourcesAndFeed();
        }}
      >
        <input
          type="search"
          placeholder="Search enabled Sources or tag:filter..."
          bind:value={query}
        />
        <button type="submit">Search</button>
      </form>

      <div class="utility">
        <button class="settings-btn" title="Search Vault & Markers (Ctrl+K)" onclick={() => (vaultSearchOpen = true)}>
          Vault (Ctrl+K)
        </button>
        <button class="settings-btn" onclick={() => (settingsOpen = true)}>Settings</button>
        <button class="hanger-btn" title="Panic cover (double Esc)" onclick={triggerPanic}>
          Do Not Disturb
        </button>
      </div>
    </header>

    <div class="source-bar">
      <button
        class={["chip", { on: sortMode === "for_you" }]}
        onclick={() => {
          sortMode = sortMode === "for_you" ? "default" : "for_you";
          refreshSourcesAndFeed();
        }}
      >
        {sortMode === "for_you" ? "★ For You (Local)" : "Default Order"}
      </button>
      <button
        class={["chip", { on: !activeSource }]}
        onclick={() => {
          activeSource = undefined;
          refreshSourcesAndFeed();
        }}
      >
        All Sources ({sources.length})
      </button>
      {#each sources as src (src.id)}
        <button
          class={["chip", { on: activeSource === src.id }]}
          onclick={() => {
            activeSource = src.id;
            refreshSourcesAndFeed();
          }}
        >
          {src.name}
        </button>
      {/each}
      <input
        class="tag-filter"
        type="text"
        placeholder="Tag filter: tag:synth -tag:spoiler"
        bind:value={tagFilter}
        onchange={refreshSourcesAndFeed}
      />
    </div>

    {#if queue.length > 0}
      <div class="queue-bar">
        <span class="queue-label">Up Next ({queue.length})</span>
        <div class="queue-pills">
          {#each queue as qItem, idx (`${qItem.key.source_id}:${qItem.key.item_id}`)}
            <span class="queue-pill">
              <button class="q-play" onclick={() => { removeQueued(idx); selectItem(qItem); }}>
                {qItem.title}
              </button>
              <button class="q-rm" onclick={() => removeQueued(idx)}>×</button>
            </span>
          {/each}
        </div>
        <button class="q-next-btn" onclick={playNextQueued}>Play Next</button>
      </div>
    {/if}

    {#if error}
      <div class="error-banner">{error}</div>
    {/if}

    {#if selectedItem}
      <PowerPlayer
        item={selectedItem}
        {resolved}
        {resolving}
        minimized={playerMinimized}
        onToggleMinimize={() => (playerMinimized = !playerMinimized)}
        onClose={() => {
          selectedItem = null;
          resolved = null;
          playerMinimized = false;
        }}
        onEnded={playNextQueued}
      />
    {/if}

    <main class="content">
      {#if mode === "watch"}
        <WatchView
          {clusters}
          {loading}
          {followedCreators}
          onSelect={selectItem}
          onEnqueue={enqueueItem}
          onToggleFollow={toggleFollowCreator}
        />
      {:else if mode === "clips"}
        <ClipsView {items} {loading} onSelect={selectItem} />
      {:else}
        <ReadView {items} {loading} />
      {/if}
    </main>
  </div>
{/if}

<style>
  .shell {
    min-height: 100vh;
    padding: 20px 28px 40px;
    max-width: 1440px;
    margin: 0 auto;
  }

  .topbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
    margin-bottom: 18px;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 20px;
  }

  .mark {
    display: inline-flex;
    align-items: center;
    gap: 9px;
    font-family: var(--font-display);
    font-size: 22px;
    font-weight: 700;
    letter-spacing: 0.08em;
    color: var(--accent);
  }

  .modes {
    display: flex;
    gap: 6px;
  }

  .modes button {
    background: transparent;
    color: var(--muted);
    border: 1px solid transparent;
    border-radius: var(--radius-sm);
    padding: 6px 12px;
    font-family: var(--font-display);
    font-size: 15px;
    font-weight: 600;
    letter-spacing: 0.04em;
    cursor: pointer;
  }

  .modes button.active {
    background: var(--bg-2);
    color: var(--ink);
    border-color: var(--border);
  }

  .search-form {
    display: flex;
    flex: 1;
    max-width: 460px;
    gap: 6px;
  }

  .search-form input {
    flex: 1;
    height: 34px;
    padding: 0 12px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--bg-2);
    color: var(--ink);
  }

  .search-form button {
    height: 34px;
    padding: 0 14px;
    border: none;
    border-radius: var(--radius-sm);
    background: var(--accent);
    color: var(--accent-ink);
    font-weight: 600;
    cursor: pointer;
  }

  .utility {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .settings-btn {
    height: 34px;
    padding: 0 12px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--bg-2);
    color: var(--ink);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }

  .hanger-btn {
    height: 34px;
    padding: 0 12px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--danger);
    background: transparent;
    color: var(--danger);
    font-family: var(--font-display);
    font-size: 12px;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    cursor: pointer;
  }

  .source-bar {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-bottom: 16px;
  }

  .chip {
    height: 32px;
    padding: 0 12px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border);
    background: var(--bg-2);
    color: var(--ink-soft);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }

  .chip.on {
    background: var(--bg-3);
    border-color: var(--accent);
    color: var(--ink);
  }

  .tag-filter {
    height: 32px;
    padding: 0 10px;
    border-radius: var(--radius-pill);
    border: 1px solid var(--border);
    background: var(--bg-2);
    color: var(--ink);
    font-size: 12px;
    min-width: 210px;
  }

  .queue-bar {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 12px;
    background: var(--bg-1);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    margin-bottom: 16px;
    overflow-x: auto;
  }

  .queue-label {
    font-family: var(--font-display);
    font-size: 12px;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--accent);
    white-space: nowrap;
  }

  .queue-pills {
    display: flex;
    gap: 6px;
    flex: 1;
    overflow-x: auto;
  }

  .queue-pill {
    display: inline-flex;
    align-items: center;
    background: var(--bg-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-pill);
    white-space: nowrap;
  }

  .q-play {
    background: transparent;
    border: none;
    color: var(--ink);
    padding: 4px 10px;
    font-size: 12px;
    max-width: 180px;
    overflow: hidden;
    text-overflow: ellipsis;
    cursor: pointer;
  }

  .q-rm {
    background: transparent;
    border: none;
    border-left: 1px solid var(--border);
    color: var(--muted);
    padding: 4px 8px;
    cursor: pointer;
  }

  .q-next-btn {
    background: var(--accent);
    color: var(--accent-ink);
    border: none;
    border-radius: var(--radius-sm);
    padding: 5px 10px;
    font-size: 12px;
    font-weight: 700;
    white-space: nowrap;
    cursor: pointer;
  }

  .error-banner {
    background: #2a1a1d;
    border: 1px solid #6a2d26;
    color: #f3c3b8;
    padding: 10px 14px;
    border-radius: var(--radius-sm);
    margin-bottom: 16px;
  }
</style>
