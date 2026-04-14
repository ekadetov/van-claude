<script lang="ts">
  import { refresh, setConfig } from '../ipc';
  import { config, searchResults } from '../store';
  import SearchBar from './SearchBar.svelte';
  import SettingsPanel from './SettingsPanel.svelte';

  let showSearch = false;
  let showSettings = false;

  async function cycleTheme() {
    const current = $config.theme;
    const next = current === 'dark' ? 'light' : current === 'light' ? 'auto' : 'dark';
    await setConfig('theme', next);
    config.update(c => ({ ...c, theme: next }));
    const resolved = next === 'auto'
      ? (window.matchMedia('(prefers-color-scheme: light)').matches ? 'light' : 'dark') : next;
    document.documentElement.setAttribute('data-theme', resolved);
  }
</script>

<div class="toolbar">
  <span class="brand">van-claude</span>
  <div class="actions">
    <button title="Search" on:click={() => { showSearch = !showSearch; if (!showSearch) searchResults.set(null); }}>
      🔍
    </button>
    <button title="Refresh" on:click={() => refresh().catch(console.error)}>↻</button>
    <button title="Theme" on:click={cycleTheme}>
      {#if $config.theme === 'dark'}🌙{:else if $config.theme === 'light'}☀️{:else}⚙️{/if}
    </button>
    <button title="Settings" on:click={() => showSettings = !showSettings}>⚙</button>
  </div>
</div>

{#if showSearch}<SearchBar />{/if}
{#if showSettings}<SettingsPanel on:close={() => showSettings = false} />{/if}

<style>
  .toolbar { display: flex; align-items: center; justify-content: space-between; padding: 6px 12px; background: var(--bg-surface); border-bottom: 1px solid var(--border); }
  .brand { font-weight: 700; font-size: 13px; color: var(--text-primary); }
  .actions { display: flex; gap: 4px; }
  button { background: none; border: none; color: var(--text-secondary); cursor: pointer; padding: 4px 6px; border-radius: 4px; font-size: 14px; }
  button:hover { background: var(--bg-hover); color: var(--text-primary); }
</style>
