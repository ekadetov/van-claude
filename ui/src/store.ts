import { writable } from 'svelte/store';
import type { Conversation, Config, IndexingProgress, ProjectManifest } from './types';
import { DEFAULT_CONFIG } from './types';

export const conversations    = writable<Conversation[]>([]);
export const config           = writable<Config>(DEFAULT_CONFIG);
export const indexing         = writable<IndexingProgress | null>(null);
export const searchResults    = writable<string[] | null>(null);
export const projects         = writable<ProjectManifest[]>([]);

/** Insert or replace a single conversation in the store. */
export function upsertConversation(conv: Conversation): void {
  conversations.update(list => {
    const idx = list.findIndex(c => c.id === conv.id);
    if (idx >= 0) {
      const updated = [...list];
      updated[idx] = conv;
      return updated;
    }
    return [conv, ...list];
  });
}

/** Remove conversations by ID. */
export function removeConversations(ids: string[]): void {
  const set = new Set(ids);
  conversations.update(list => list.filter(c => !set.has(c.id)));
}
