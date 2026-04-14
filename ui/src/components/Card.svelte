<script lang="ts">
  import { openInTerminal, openInEditor } from '../ipc';
  import type { Conversation } from '../types';

  export let conversation: Conversation;

  function statusIcon(c: Conversation): string {
    if (c.hasError) return '❌';
    if (c.isRateLimited) return '⏳';
    if (c.hasQuestion) return '❓';
    if (c.isInterrupted) return '⏸';
    return '';
  }

  async function open() {
    if (conversation.workspacePath && conversation.id) {
      await openInTerminal(conversation.workspacePath, conversation.id);
    }
  }
</script>

<div class="card" class:has-error={conversation.hasError} role="button" tabindex="0"
     on:dblclick={open} on:keydown={e => e.key === 'Enter' && open()}>
  <div class="card-title">
    {#if statusIcon(conversation)}<span class="status-icon">{statusIcon(conversation)}</span>{/if}
    {conversation.title}
  </div>
  {#if conversation.description}
    <div class="card-desc">{conversation.description}</div>
  {/if}
  {#if conversation.gitBranch}
    <div class="card-branch">{conversation.gitBranch}</div>
  {/if}
  {#if conversation.lastActivity}
    <div class="card-activity">
      <span class="activity-tool">{conversation.lastActivity.toolName}</span>
      {#if conversation.lastActivity.summary}
        <span class="activity-summary">{conversation.lastActivity.summary}</span>
      {/if}
    </div>
  {/if}
</div>

<style>
  .card {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 8px 10px;
    cursor: grab;
    user-select: none;
    transition: background 0.1s;
  }
  .card:hover { background: var(--bg-hover); }
  .card.has-error { border-left: 3px solid var(--error); }
  .card-title { font-size: 12px; font-weight: 500; color: var(--text-primary); display: flex; gap: 4px; align-items: flex-start; }
  .status-icon { flex-shrink: 0; }
  .card-desc { font-size: 11px; color: var(--text-secondary); margin-top: 4px; overflow: hidden; display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; }
  .card-branch { font-size: 10px; color: var(--text-muted); margin-top: 4px; font-family: monospace; }
  .card-activity { font-size: 10px; color: var(--text-muted); margin-top: 4px; display: flex; gap: 4px; }
  .activity-tool { font-weight: 600; color: var(--accent); }
  .activity-summary { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
