<script lang="ts">
  import { conversations } from '../store';
  import Column from './Column.svelte';
  import type { ConversationStatus } from '../types';

  const COLUMNS: { id: ConversationStatus; label: string }[] = [
    { id: 'todo',        label: 'To Do' },
    { id: 'needs-input', label: 'Needs Input' },
    { id: 'in-progress', label: 'In Progress' },
    { id: 'in-review',   label: 'In Review' },
    { id: 'done',        label: 'Done' },
    { id: 'cancelled',   label: 'Cancelled' },
  ];
</script>

<div class="board">
  {#each COLUMNS as col (col.id)}
    <Column
      status={col.id}
      label={col.label}
      items={$conversations.filter(c => c.status === col.id)}
    />
  {/each}
</div>

<style>
  .board {
    display: flex;
    flex: 1;
    gap: var(--gap);
    padding: var(--gap);
    overflow-x: auto;
    overflow-y: hidden;
  }
</style>
