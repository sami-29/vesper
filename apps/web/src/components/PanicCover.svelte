<script lang="ts">
  interface Props {
    active: boolean;
    onResume: () => void;
  }

  let { active, onResume }: Props = $props();
</script>

{#if active}
  <div class="panic-cover" role="dialog" aria-modal="true" aria-label="Workspace notes">
    <div class="panic-sheet">
      <header>
        <span class="panic-tag">Q4 Notes</span>
        <button class="panic-resume" onclick={onResume}>Return</button>
      </header>
      <h1>Reading &amp; Architecture Notes</h1>
      <p>
        Review local indexing benchmarks, verify offline cache invalidation, and confirm
        serialization latency stays under 5ms on cold start.
      </p>
      <ul>
        <li>SQLite WAL check — complete</li>
        <li>Font subsetting verification — pending</li>
        <li>Release signing checklist — scheduled</li>
      </ul>
    </div>
  </div>
{/if}

<style>
  .panic-cover {
    position: fixed;
    inset: 0;
    z-index: 9999;
    background: #fbfaf7;
    color: #26221e;
    display: grid;
    place-items: center;
    padding: 32px;
  }

  .panic-sheet {
    max-width: 640px;
    width: 100%;
    border: 1px solid #e3ddd3;
    border-radius: 12px;
    padding: 32px;
    background: #ffffff;
  }

  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 16px;
  }

  .panic-tag {
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: #6b6560;
    font-weight: 600;
  }

  .panic-resume {
    border: 1px solid #d6cfc3;
    background: transparent;
    color: #6b6560;
    border-radius: 6px;
    padding: 6px 12px;
    cursor: pointer;
    font-size: 12px;
  }

  h1 {
    margin: 0 0 12px;
    font-size: 22px;
  }

  p,
  li {
    color: #4f4a45;
  }
</style>
