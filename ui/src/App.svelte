<script lang="ts">
  import { onMount } from 'svelte';
  import { initIpc, refresh, getConfig } from './ipc';
  import { config } from './store';
  import Board from './components/Board.svelte';
  import Toolbar from './components/Toolbar.svelte';
  import IndexingProgress from './components/IndexingProgress.svelte';
  import './styles/global.css';

  let ready = false;

  onMount(async () => {
    await initIpc();
    const cfg = await getConfig();
    config.set(cfg);
    applyTheme(cfg.theme);
    await refresh();
    ready = true;
  });

  function applyTheme(theme: string) {
    const resolved = theme === 'auto'
      ? (window.matchMedia('(prefers-color-scheme: light)').matches ? 'light' : 'dark')
      : theme;
    document.documentElement.setAttribute('data-theme', resolved);
  }
</script>

<div id="app-shell">
  <Toolbar />
  <IndexingProgress />
  {#if ready}
    <Board />
  {:else}
    <div class="loading">Loading...</div>
  {/if}
</div>

<style>
  #app-shell { display: flex; flex-direction: column; height: 100vh; overflow: hidden; }
  .loading { display: flex; align-items: center; justify-content: center; flex: 1; color: var(--text-muted); }
</style>
