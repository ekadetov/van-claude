import { describe, it, expect, beforeEach } from 'vitest';
import { get } from 'svelte/store';
import { conversations, upsertConversation, removeConversations } from './store';
import type { Conversation } from './types';

function makeConv(id: string, status: Conversation['status'] = 'todo'): Conversation {
  return {
    id,
    title: `Conv ${id}`,
    description: '',
    category: 'task',
    status,
    lastMessage: '',
    agents: [],
    hasError: false,
    isInterrupted: false,
    hasQuestion: false,
    isRateLimited: false,
    createdAt: '2024-01-01T00:00:00Z',
    updatedAt: '2024-01-01T00:00:00Z',
    provider: 'claude-code',
  };
}

beforeEach(() => {
  conversations.set([]);
});

describe('upsertConversation', () => {
  it('adds a new conversation to the front of the list', () => {
    upsertConversation(makeConv('a'));
    upsertConversation(makeConv('b'));
    const list = get(conversations);
    expect(list).toHaveLength(2);
    expect(list[0].id).toBe('b');
    expect(list[1].id).toBe('a');
  });

  it('updates an existing conversation in-place without duplicating', () => {
    upsertConversation(makeConv('a', 'todo'));
    upsertConversation(makeConv('b', 'todo'));
    upsertConversation({ ...makeConv('a'), status: 'done', title: 'Updated' });
    const list = get(conversations);
    expect(list).toHaveLength(2);
    const updated = list.find(c => c.id === 'a')!;
    expect(updated.status).toBe('done');
    expect(updated.title).toBe('Updated');
  });

  it('preserves index position when updating (does not move to front)', () => {
    upsertConversation(makeConv('a'));
    upsertConversation(makeConv('b'));
    // list is [b, a]; update 'a' -- it should stay at index 1
    upsertConversation({ ...makeConv('a'), title: 'Changed' });
    const list = get(conversations);
    expect(list[1].id).toBe('a');
    expect(list[0].id).toBe('b');
  });
});

describe('removeConversations', () => {
  it('removes conversations by id', () => {
    upsertConversation(makeConv('a'));
    upsertConversation(makeConv('b'));
    upsertConversation(makeConv('c'));
    removeConversations(['a', 'c']);
    const list = get(conversations);
    expect(list).toHaveLength(1);
    expect(list[0].id).toBe('b');
  });

  it('is a noop for unknown ids', () => {
    upsertConversation(makeConv('a'));
    removeConversations(['does-not-exist']);
    expect(get(conversations)).toHaveLength(1);
  });

  it('handles removing all conversations', () => {
    upsertConversation(makeConv('a'));
    upsertConversation(makeConv('b'));
    removeConversations(['a', 'b']);
    expect(get(conversations)).toHaveLength(0);
  });
});

describe('initial state', () => {
  it('conversations starts empty', () => {
    expect(get(conversations)).toEqual([]);
  });
});
