<script lang="ts">
  import { search } from '../ipc';
  import { searchResults } from '../store';

  let query = '';
  let timer: ReturnType<typeof setTimeout>;

  function onInput() {
    clearTimeout(timer);
    if (!query.trim()) { searchResults.set(null); return; }
    timer = setTimeout(async () => {
      const ids = await search(query);
      searchResults.set(ids);
    }, 300);
  }

  function clear() { query = ''; searchResults.set(null); }
</script>

<div class="search-bar">
  <input type="text" bind:value={query} on:input={onInput} placeholder="Search conversations..." />
  {#if query}<button on:click={clear}>x</button>{/if}
</div>

<style>
  .search-bar { display: flex; align-items: center; gap: 4px; padding: 4px 8px; background: var(--bg-surface); border-bottom: 1px solid var(--border); }
  input { flex: 1; background: var(--bg-card); border: 1px solid var(--border); border-radius: var(--radius); color: var(--text-primary); padding: 4px 8px; font-size: 12px; outline: none; }
  input:focus { border-color: var(--accent); }
  button { background: none; border: none; color: var(--text-muted); cursor: pointer; font-size: 14px; padding: 2px 4px; }
</style>
