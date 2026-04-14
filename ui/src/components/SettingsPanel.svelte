<script lang="ts">
  import { createEventDispatcher } from 'svelte';
  import { config } from '../store';
  import { setConfig } from '../ipc';

  const dispatch = createEventDispatcher();

  async function update(key: string, value: unknown) {
    await setConfig(key, value);
  }
</script>

<div class="panel">
  <div class="panel-header">
    <span>Settings</span>
    <button on:click={() => dispatch('close')}>x</button>
  </div>
  <div class="panel-body">
    <label>
      <input type="checkbox" checked={$config.showTaskDescription}
        on:change={e => update('showTaskDescription', e.currentTarget.checked)} />
      Show task description
    </label>
    <label>
      <input type="checkbox" checked={$config.showTaskLatest}
        on:change={e => update('showTaskLatest', e.currentTarget.checked)} />
      Show latest activity
    </label>
    <label>
      <input type="checkbox" checked={$config.showTaskGitBranch}
        on:change={e => update('showTaskGitBranch', e.currentTarget.checked)} />
      Show git branch
    </label>
    <label class="text-field">
      Claude Code path
      <input type="text" value={$config.claudeCodePath}
        on:change={e => update('claudeCodePath', e.currentTarget.value)} />
    </label>
  </div>
</div>

<style>
  .panel { position: absolute; right: 12px; top: 40px; z-index: 100; background: var(--bg-surface); border: 1px solid var(--border); border-radius: var(--radius); width: 280px; box-shadow: 0 4px 12px rgba(0,0,0,0.3); }
  .panel-header { display: flex; justify-content: space-between; align-items: center; padding: 8px 12px; border-bottom: 1px solid var(--border); font-weight: 600; font-size: 12px; }
  .panel-body { padding: 12px; display: flex; flex-direction: column; gap: 10px; }
  label { display: flex; align-items: center; gap: 8px; font-size: 12px; color: var(--text-primary); cursor: pointer; }
  label.text-field { flex-direction: column; align-items: flex-start; gap: 4px; }
  input[type="text"] { width: 100%; background: var(--bg-card); border: 1px solid var(--border); border-radius: 4px; color: var(--text-primary); padding: 4px 8px; font-size: 12px; }
  button { background: none; border: none; color: var(--text-muted); cursor: pointer; font-size: 16px; }
</style>
