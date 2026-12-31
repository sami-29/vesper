<script lang="ts">
  import Hls from "hls.js";
  import { api, formatDuration, type Marker, type MediaItem, type ResolvedStream } from "../lib/api";
  import { cueAtTime, parseStoryboardVtt, type StoryboardCue } from "../lib/vtt";

  interface Props {
    item: MediaItem;
    resolved: ResolvedStream | null;
    resolving: boolean;
    minimized: boolean;
    onToggleMinimize: () => void;
    onClose: () => void;
    onEnded?: () => void;
  }

  let { item, resolved, resolving, minimized, onToggleMinimize, onClose, onEnded }: Props = $props();

  let videoEl = $state<HTMLVideoElement | null>(null);
  let selectedStreamIdx = $state(0);
  let currentTime = $state(0);
  let duration = $state(0);
  let paused = $state(true);
  let playbackRate = $state(1);
  let cinemaMode = $state(false);

  // A-B Segment Loop state
  let loopA = $state<number | null>(null);
  let loopB = $state<number | null>(null);

  // Markers & Storyboard
  let markers = $state<Marker[]>([]);
  let markerLabel = $state("");
  let storyboardCues = $state<StoryboardCue[]>([]);
  let hoverSec = $state<number | null>(null);
  let hoverPct = $state(0);

  let maxPosition = 0;
  let lastHistoryPushMs = 0;
  let hlsInstance: Hls | null = null;

  const SPEEDS = [0.5, 0.75, 1, 1.25, 1.5, 2];

  let activeStream = $derived(
    resolved && resolved.streams.length > 0
      ? (resolved.streams[selectedStreamIdx] ?? resolved.streams[0])
      : null
  );

  let hoverCue = $derived(hoverSec !== null ? cueAtTime(storyboardCues, hoverSec) : null);

  let canonicalKey = $derived(`${item.key.source_id}:${item.key.item_id}`);

  // Reset per-item state & load persisted Markers from encrypted Vault
  $effect(() => {
    const key = canonicalKey;
    selectedStreamIdx = 0;
    loopA = null;
    loopB = null;
    maxPosition = 0;
    markers = [];
    api
      .listMarkers(key)
      .then((list) => {
        if (canonicalKey === key) markers = list;
      })
      .catch(() => {});
  });

  // Load VTT storyboard if provided by Source plugin
  $effect(() => {
    const vttUrl = resolved?.storyboard_vtt;
    storyboardCues = [];
    if (!vttUrl) return;
    fetch(vttUrl)
      .then((r) => (r.ok ? r.text() : ""))
      .then((text) => {
        if (text) storyboardCues = parseStoryboardVtt(text, vttUrl);
      })
      .catch(() => {});
  });

  // Attach HLS.js or direct MP4 source cleanly
  $effect(() => {
    const el = videoEl;
    const stream = activeStream;
    if (!el || !stream) return;

    if (hlsInstance) {
      hlsInstance.destroy();
      hlsInstance = null;
    }

    if (stream.kind === "hls" && Hls.isSupported()) {
      const hls = new Hls({ enableWorker: true });
      hls.loadSource(stream.url);
      hls.attachMedia(el);
      hlsInstance = hls;
    } else {
      el.src = stream.url;
    }

    return () => {
      if (hlsInstance) {
        hlsInstance.destroy();
        hlsInstance = null;
      }
    };
  });

  function pushHistory(force = false) {
    const now = Date.now();
    if (!force && now - lastHistoryPushMs < 10_000) return;
    if (duration <= 0) return;
    lastHistoryPushMs = now;
    const ratio = Math.min(1, Math.max(0, maxPosition / duration));
    api
      .recordHistory({
        item_key: canonicalKey,
        last_position_sec: currentTime,
        max_position_sec: maxPosition,
        completion_ratio: ratio
      })
      .catch(() => {});
  }

  function handleTimeUpdate() {
    if (!videoEl) return;
    currentTime = videoEl.currentTime;
    if (currentTime > maxPosition) maxPosition = currentTime;

    if (loopA !== null && loopB !== null && loopB > loopA && currentTime >= loopB) {
      videoEl.currentTime = loopA;
    }
    pushHistory(false);
  }

  function handleLoadedMetadata() {
    if (!videoEl) return;
    duration = Number.isFinite(videoEl.duration) ? videoEl.duration : (item.duration_sec ?? 0);
    videoEl.playbackRate = playbackRate;
  }

  function togglePlay() {
    if (!videoEl) return;
    if (videoEl.paused) {
      videoEl.play().catch(() => {});
    } else {
      videoEl.pause();
    }
  }

  function seekTo(sec: number) {
    if (!videoEl || duration <= 0) return;
    videoEl.currentTime = Math.max(0, Math.min(duration, sec));
  }

  function frameStep(deltaFrames: number) {
    if (!videoEl) return;
    videoEl.pause();
    seekTo(videoEl.currentTime + deltaFrames / 30);
  }

  function setSpeed(rate: number) {
    playbackRate = rate;
    if (videoEl) videoEl.playbackRate = rate;
  }

  async function togglePiP() {
    if (!videoEl || !document.pictureInPictureEnabled) return;
    try {
      if (document.pictureInPictureElement) {
        await document.exitPictureInPicture();
      } else {
        await videoEl.requestPictureInPicture();
      }
    } catch {
      // Browser may block PiP if not ready.
    }
  }

  function setPointA() {
    loopA = currentTime;
    if (loopB !== null && loopB <= loopA) loopB = null;
  }

  function setPointB() {
    if (loopA === null) {
      loopA = Math.max(0, currentTime - 5);
    }
    if (currentTime > loopA) {
      loopB = currentTime;
    }
  }

  function clearLoop() {
    loopA = null;
    loopB = null;
  }

  async function addMarker(asLoop = false) {
    const start = asLoop && loopA !== null ? loopA : currentTime;
    const end = asLoop && loopB !== null && loopB > start ? loopB : null;
    const label =
      markerLabel.trim() ||
      (end !== null
        ? `Loop ${formatDuration(Math.floor(start))}–${formatDuration(Math.floor(end))}`
        : `Marker ${formatDuration(Math.floor(start))}`);
    const id = `mk-${Date.now()}-${Math.random().toString(36).slice(2, 7)}`;
    try {
      const saved = await api.saveMarker({
        id,
        item_key: canonicalKey,
        start_sec: start,
        end_sec: end,
        label,
        tags: end !== null ? ["mood:loop"] : ["mood:marker"]
      });
      markers = [...markers, saved].sort((a, b) => a.start_sec - b.start_sec);
      markerLabel = "";
    } catch {
      // Ignore transient vault error.
    }
  }

  async function removeMarker(id: string) {
    try {
      await api.deleteMarker(id);
      markers = markers.filter((m) => m.id !== id);
    } catch {
      // Ignore transient error.
    }
  }

  function jumpToMarker(m: Marker) {
    seekTo(m.start_sec);
    if (m.end_sec !== null) {
      loopA = m.start_sec;
      loopB = m.end_sec;
    } else {
      clearLoop();
    }
    if (videoEl && videoEl.paused) {
      videoEl.play().catch(() => {});
    }
  }

  function onScrubMove(e: MouseEvent) {
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const pct = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
    hoverPct = pct * 100;
    hoverSec = duration > 0 ? pct * duration : null;
  }

  function onScrubClick(e: MouseEvent) {
    if (duration <= 0) return;
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const pct = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
    seekTo(pct * duration);
  }

  function handleShortcuts(e: KeyboardEvent) {
    if (minimized) return;
    const tag = (e.target as HTMLElement | null)?.tagName;
    if (tag === "INPUT" || tag === "TEXTAREA") return;

    if (e.key === ",") {
      e.preventDefault();
      frameStep(-1);
    } else if (e.key === ".") {
      e.preventDefault();
      frameStep(1);
    } else if (e.key === "[") {
      e.preventDefault();
      setPointA();
    } else if (e.key === "]") {
      e.preventDefault();
      setPointB();
    } else if (e.key.toLowerCase() === "m") {
      e.preventDefault();
      addMarker(false);
    }
  }
</script>

<svelte:window onkeydown={handleShortcuts} />

<section class={["power-player", { minimized, cinema: cinemaMode && !minimized }]}>
  <header class="player-head">
    <div class="title-col">
      <span class="src-pill">{item.key.source_id}</span>
      <h2>{item.title}</h2>
    </div>
    <div class="head-actions">
      {#if !minimized}
        <button class="ctrl-btn" onclick={() => (cinemaMode = !cinemaMode)}>
          {cinemaMode ? "Standard" : "Cinema"}
        </button>
        <button class="ctrl-btn" onclick={togglePiP}>PiP</button>
      {/if}
      <button class="ctrl-btn" onclick={onToggleMinimize}>
        {minimized ? "Expand" : "Mini-Player"}
      </button>
      <button
        class="ctrl-btn close"
        onclick={() => {
          pushHistory(true);
          onClose();
        }}
      >
        Close
      </button>
    </div>
  </header>

  <div class="stage">
    {#if resolving}
      <div class="placeholder">Resolving fresh Stream...</div>
    {:else if activeStream}
      <!-- svelte-ignore a11y_media_has_caption, a11y_autoplay -->
      <video
        bind:this={videoEl}
        class="video-el"
        controls={minimized}
        autoplay
        ontimeupdate={handleTimeUpdate}
        onloadedmetadata={handleLoadedMetadata}
        onplay={() => (paused = false)}
        onpause={() => {
          paused = true;
          pushHistory(true);
        }}
        onended={() => {
          pushHistory(true);
          if (loopA === null || loopB === null) onEnded?.();
        }}
      ></video>
    {:else}
      <div class="placeholder">No playable Stream returned by Source.</div>
    {/if}
  </div>

  {#if !minimized}
    <!-- Interactive Timeline Scrubber with VTT Sprite Preview, Marker Pins & A-B Loop Highlight -->
    <div class="timeline-wrap">
      {#if hoverSec !== null}
        <div class="hover-tip" style={`left: clamp(80px, ${hoverPct}%, calc(100% - 80px))`}>
          {#if hoverCue}
            <div
              class="sprite-box"
              style={`width:${hoverCue.w}px;height:${hoverCue.h}px;background-image:url(${hoverCue.url});background-position:-${hoverCue.x}px -${hoverCue.y}px;`}
            ></div>
          {/if}
          <span>{formatDuration(Math.floor(hoverSec))}</span>
        </div>
      {/if}

      <div
        class="scrubber"
        role="slider"
        tabindex="0"
        aria-label="Timeline scrubber"
        aria-valuemin={0}
        aria-valuemax={Math.floor(duration)}
        aria-valuenow={Math.floor(currentTime)}
        onmousemove={onScrubMove}
        onmouseleave={() => (hoverSec = null)}
        onclick={onScrubClick}
        onkeydown={(e) => {
          if (e.key === "ArrowRight") seekTo(currentTime + 5);
          if (e.key === "ArrowLeft") seekTo(currentTime - 5);
        }}
      >
        {#if duration > 0 && loopA !== null && loopB !== null}
          <div
            class="loop-band"
            style={`left:${(loopA / duration) * 100}%;width:${((loopB - loopA) / duration) * 100}%`}
          ></div>
        {/if}

        <div
          class="progress-fill"
          style={`width:${duration > 0 ? (currentTime / duration) * 100 : 0}%`}
        ></div>

        {#if duration > 0}
          {#each markers as m (m.id)}
            <button
              class={["marker-pin", { loop: m.end_sec !== null }]}
              style={`left:${(m.start_sec / duration) * 100}%`}
              title={`${m.label} (${formatDuration(Math.floor(m.start_sec))})`}
              onclick={(e) => {
                e.stopPropagation();
                jumpToMarker(m);
              }}
            ></button>
          {/each}
        {/if}
      </div>
    </div>

    <!-- Transport, Speed, Frame-Step, Quality & A-B Loop Bar -->
    <div class="hud-row">
      <div class="hud-group">
        <button class="btn-accent" onclick={togglePlay}>{paused ? "Play" : "Pause"}</button>
        <button class="ctrl-btn" title="Previous frame (,)" onclick={() => frameStep(-1)}>
          -1f
        </button>
        <button class="ctrl-btn" title="Next frame (.)" onclick={() => frameStep(1)}>+1f</button>
        <span class="time-readout">
          {formatDuration(Math.floor(currentTime)) || "0:00"} /
          {formatDuration(Math.floor(duration)) || "0:00"}
        </span>
      </div>

      <div class="hud-group">
        <button class={["ctrl-btn", { active: loopA !== null }]} onclick={setPointA}>
          A {loopA !== null ? formatDuration(Math.floor(loopA)) : "["}
        </button>
        <button class={["ctrl-btn", { active: loopB !== null }]} onclick={setPointB}>
          B {loopB !== null ? formatDuration(Math.floor(loopB)) : "]"}
        </button>
        {#if loopA !== null && loopB !== null}
          <button class="btn-accent" onclick={() => addMarker(true)}>Save Loop</button>
          <button class="ctrl-btn" onclick={clearLoop}>Clear</button>
        {/if}
      </div>

      <div class="hud-group">
        <select
          class="select-ctrl"
          aria-label="Playback speed"
          value={playbackRate}
          onchange={(e) => setSpeed(Number((e.currentTarget as HTMLSelectElement).value))}
        >
          {#each SPEEDS as s (s)}
            <option value={s}>{s}x</option>
          {/each}
        </select>

        {#if resolved && resolved.streams.length > 1}
          <select
            class="select-ctrl"
            aria-label="Stream quality"
            value={selectedStreamIdx}
            onchange={(e) => (selectedStreamIdx = Number((e.currentTarget as HTMLSelectElement).value))}
          >
            {#each resolved.streams as st, idx (st.url)}
              <option value={idx}>{st.quality ?? st.kind.toUpperCase()}</option>
            {/each}
          </select>
        {/if}
      </div>
    </div>

    <!-- Timestamped Markers Bar -->
    <div class="markers-bar">
      <form
        class="marker-form"
        onsubmit={(e) => {
          e.preventDefault();
          addMarker(false);
        }}
      >
        <input
          type="text"
          placeholder="Add Marker at current time (shortcut: M)..."
          bind:value={markerLabel}
        />
        <button type="submit" class="ctrl-btn">+ Marker</button>
      </form>

      {#if markers.length > 0}
        <div class="marker-list">
          {#each markers as m (m.id)}
            <div class="marker-pill">
              <button class="marker-jump" onclick={() => jumpToMarker(m)}>
                <span class="mk-time">
                  {formatDuration(Math.floor(m.start_sec))}{m.end_sec !== null
                    ? `–${formatDuration(Math.floor(m.end_sec))}`
                    : ""}
                </span>
                <span>{m.label}</span>
              </button>
              <button
                class="mk-del"
                title="Delete marker"
                onclick={() => removeMarker(m.id)}
              >
                ×
              </button>
            </div>
          {/each}
        </div>
      {/if}
    </div>
  {/if}
</section>

<style>
  .power-player {
    background: var(--bg-1);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    padding: 16px;
    margin-bottom: 24px;
  }

  .power-player.cinema {
    margin-inline: -16px;
    border-radius: var(--radius-md);
  }

  .power-player.minimized {
    position: fixed;
    right: 20px;
    bottom: 20px;
    width: 340px;
    margin: 0;
    padding: 10px;
    z-index: 900;
    box-shadow: 0 14px 40px rgba(0, 0, 0, 0.55);
  }

  .player-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
    margin-bottom: 10px;
  }

  .title-col {
    min-width: 0;
  }

  .title-col h2 {
    font-family: var(--font-display);
    font-size: 20px;
    margin: 2px 0 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .minimized .title-col h2 {
    font-size: 14px;
  }

  .src-pill {
    font-family: var(--font-display);
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--accent);
  }

  .head-actions {
    display: flex;
    gap: 6px;
    flex-shrink: 0;
  }

  .stage {
    background: #000;
    border-radius: var(--radius-md);
    overflow: hidden;
    aspect-ratio: 16 / 9;
    display: grid;
    place-items: center;
  }

  .video-el {
    width: 100%;
    height: 100%;
  }

  .placeholder {
    color: var(--muted);
    font-size: 13px;
  }

  .timeline-wrap {
    position: relative;
    padding: 12px 0 6px;
  }

  .hover-tip {
    position: absolute;
    bottom: 26px;
    transform: translateX(-50%);
    background: var(--bg-0);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    padding: 4px 6px;
    text-align: center;
    font-size: 11px;
    color: var(--accent);
    pointer-events: none;
    z-index: 20;
  }

  .sprite-box {
    border-radius: 4px;
    margin-bottom: 4px;
    background-repeat: no-repeat;
  }

  .scrubber {
    position: relative;
    height: 10px;
    background: var(--bg-3);
    border-radius: var(--radius-pill);
    cursor: pointer;
  }

  .loop-band {
    position: absolute;
    top: 0;
    bottom: 0;
    background: rgba(201, 162, 90, 0.35);
    border-inline: 2px solid var(--accent);
  }

  .progress-fill {
    height: 100%;
    background: var(--accent);
    border-radius: var(--radius-pill);
    pointer-events: none;
  }

  .marker-pin {
    position: absolute;
    top: -3px;
    width: 8px;
    height: 16px;
    transform: translateX(-50%);
    background: var(--ink);
    border: 1px solid var(--bg-0);
    border-radius: 3px;
    padding: 0;
    cursor: pointer;
  }

  .marker-pin.loop {
    background: var(--danger);
  }

  .hud-row {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
    margin-top: 8px;
  }

  .hud-group {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .time-readout {
    font-family: var(--font-display);
    font-size: 13px;
    color: var(--ink-soft);
    margin-left: 4px;
  }

  .btn-accent {
    background: var(--accent);
    color: var(--accent-ink);
    border: none;
    border-radius: var(--radius-sm);
    height: 30px;
    padding: 0 12px;
    font-size: 12px;
    font-weight: 700;
    cursor: pointer;
  }

  .ctrl-btn,
  .select-ctrl {
    background: var(--bg-2);
    color: var(--ink);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    height: 30px;
    padding: 0 10px;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }

  .ctrl-btn.active {
    border-color: var(--accent);
    color: var(--accent);
  }

  .markers-bar {
    margin-top: 12px;
    padding-top: 12px;
    border-top: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .marker-form {
    display: flex;
    gap: 8px;
  }

  .marker-form input {
    flex: 1;
    height: 32px;
    padding: 0 10px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--bg-2);
    color: var(--ink);
  }

  .marker-list {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .marker-pill {
    display: inline-flex;
    align-items: center;
    background: var(--bg-2);
    border: 1px solid var(--border);
    border-radius: var(--radius-pill);
    overflow: hidden;
  }

  .marker-jump {
    background: transparent;
    border: none;
    color: var(--ink);
    padding: 4px 10px;
    font-size: 12px;
    display: inline-flex;
    gap: 6px;
    cursor: pointer;
  }

  .mk-time {
    color: var(--accent);
    font-weight: 700;
  }

  .mk-del {
    background: transparent;
    border: none;
    border-left: 1px solid var(--border);
    color: var(--muted);
    padding: 4px 8px;
    cursor: pointer;
  }
</style>
