<script lang="ts">
  import { dndzone } from 'svelte-dnd-action';
  import { moveConversation } from '../ipc';
  import { upsertConversation } from '../store';
  import Card from './Card.svelte';
  import type { Conversation, ConversationStatus } from '../types';

  export let status: ConversationStatus;
  export let label: string;
  export let items: Conversation[];

  function handleDnd(e: CustomEvent<{ items: Conversation[] }>) {
    items = e.detail.items;
  }

  async function handleDrop(e: CustomEvent<{ items: Conversation[] }>) {
    items = e.detail.items;
    // Only call moveConversation for items that were dragged INTO this column
    // (they still carry their source column's status; items native to this column have status === this column's status)
    for (const item of items) {
      if (item.status !== status) {
        await moveConversation(item.id, status);
        upsertConversation({ ...item, status });
      }
    }
  }
</script>

<div class="column">
  <h3 class="column-header">{label} <span class="count">{items.length}</span></h3>
  <div
    class="column-body"
    use:dndzone={{ items, flipDurationMs: 150 }}
    on:consider={handleDnd}
    on:finalize={handleDrop}
  >
    {#each items as item (item.id)}
      <Card conversation={item} />
    {/each}
  </div>
</div>

<style>
  .column {
    display: flex;
    flex-direction: column;
    min-width: 220px;
    width: 220px;
    background: var(--bg-surface);
    border-radius: var(--radius);
    border: 1px solid var(--border);
    overflow: hidden;
  }
  .column-header {
    padding: 8px 12px;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-secondary);
    border-bottom: 1px solid var(--border);
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .count {
    background: var(--bg-hover);
    border-radius: 10px;
    padding: 1px 6px;
    font-size: 10px;
  }
  .column-body {
    flex: 1;
    overflow-y: auto;
    padding: 6px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-height: 40px;
  }
</style>
