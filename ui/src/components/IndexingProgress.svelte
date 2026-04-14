<script lang="ts">
  import { indexing } from '../store';
</script>

{#if $indexing}
  <div class="progress-bar-wrap">
    <div class="progress-label">
      {#if $indexing.phase === 'discovery'}
        Discovering projects...
      {:else if $indexing.phase === 'scanning'}
        Scanning {$indexing.currentProject ?? ''} ({$indexing.scannedProjects}/{$indexing.totalProjects})
      {:else}
        Done
      {/if}
    </div>
    {#if $indexing.totalProjects > 0}
      <div class="bar">
        <div class="fill" style="width: {Math.round($indexing.scannedProjects / $indexing.totalProjects * 100)}%"></div>
      </div>
    {/if}
  </div>
{/if}

<style>
  .progress-bar-wrap {
    padding: 4px 12px;
    background: var(--bg-surface);
    border-bottom: 1px solid var(--border);
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .progress-label { font-size: 11px; color: var(--text-muted); white-space: nowrap; }
  .bar { flex: 1; height: 3px; background: var(--border); border-radius: 2px; overflow: hidden; }
  .fill { height: 100%; background: var(--accent); transition: width 0.3s; }
</style>
