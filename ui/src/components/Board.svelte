<script lang="ts">
  import { conversations, searchResults } from '../store';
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

  $: resultSet = ($searchResults && $searchResults.length > 0)
    ? new Set($searchResults)
    : null;
  $: filtered = resultSet
    ? $conversations.filter(c => resultSet!.has(c.id))
    : $conversations;
</script>

<div class="board">
  {#each COLUMNS as col (col.id)}
    <Column
      status={col.id}
      label={col.label}
      items={filtered.filter(c => c.status === col.id)}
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
