import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { ConversationStatus, Config, Conversation, IndexingProgress } from './types';
import { conversations, config, indexing, upsertConversation, removeConversations } from './store';

let _unlisteners: Array<() => void> = [];

/** Register all Tauri event listeners. Call once on app mount.
 * Calling again will clean up previous listeners first. */
export async function initIpc(): Promise<void> {
  // Clean up any previous listeners
  _unlisteners.forEach(fn => fn());
  _unlisteners = [];

  _unlisteners.push(
    await listen<Conversation[]>('van-claude://conversations-updated', e => {
      conversations.set(e.payload);
    }),
    await listen<Conversation>('van-claude://conversation-updated', e => {
      upsertConversation(e.payload);
    }),
    await listen<string[]>('van-claude://conversations-removed', e => {
      removeConversations(e.payload);
    }),
    await listen<IndexingProgress>('van-claude://indexing-progress', e => {
      indexing.set(e.payload);
      if (e.payload.phase === 'complete') {
        setTimeout(() => indexing.set(null), 1500);
      }
    }),
    await listen<Config>('van-claude://settings-updated', e => {
      config.set(e.payload);
    }),
    await listen<string>('van-claude://error', e => {
      console.error('van-claude backend error:', e.payload);
    }),
  );
}

// -- Commands ------------------------------------------------------------------

export const refresh = (): Promise<void> =>
  invoke('refresh');

export const moveConversation = (id: string, newStatus: ConversationStatus): Promise<void> =>
  invoke('move_conversation', { id, new_status: newStatus });

export const getConfig = (): Promise<Config> =>
  invoke('get_config');

export const setConfig = (key: string, value: unknown): Promise<void> =>
  invoke('set_config', { key, value });

export const search = (query: string): Promise<string[]> =>
  invoke('search_conversations', { query });

export const openInTerminal = (workspacePath: string, sessionId: string): Promise<void> =>
  invoke('open_in_terminal', { workspacePath, sessionId });

export const openInEditor = (workspacePath: string, editor: string): Promise<void> =>
  invoke('open_in_editor', { workspacePath, editor });
