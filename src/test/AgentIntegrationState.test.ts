import fs from 'fs';
import os from 'os';
import path from 'path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { getAgentIntegrationState } from '../extension';

describe('getAgentIntegrationState', () => {
  let tmpDir: string;

  beforeEach(() => {
    tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'van-claude-agent-test-'));
  });

  afterEach(() => {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  });

  it('returns "missing" when VAN-CLAUDE.AGENTS.md does not exist', () => {
    expect(getAgentIntegrationState(tmpDir)).toBe('missing');
  });

  it('returns "unreferenced" when VAN-CLAUDE.AGENTS.md exists but neither AGENTS.md nor CLAUDE.md reference it', () => {
    fs.writeFileSync(path.join(tmpDir, 'VAN-CLAUDE.AGENTS.md'), '# Agent instructions');
    expect(getAgentIntegrationState(tmpDir)).toBe('unreferenced');
  });

  it('returns "unreferenced" when AGENTS.md exists but does not mention VAN-CLAUDE.AGENTS.md', () => {
    fs.writeFileSync(path.join(tmpDir, 'VAN-CLAUDE.AGENTS.md'), '# Agent instructions');
    fs.writeFileSync(path.join(tmpDir, 'AGENTS.md'), '# Other agents config');
    expect(getAgentIntegrationState(tmpDir)).toBe('unreferenced');
  });

  it('returns "unreferenced" when CLAUDE.md exists but does not mention VAN-CLAUDE.AGENTS.md', () => {
    fs.writeFileSync(path.join(tmpDir, 'VAN-CLAUDE.AGENTS.md'), '# Agent instructions');
    fs.writeFileSync(path.join(tmpDir, 'CLAUDE.md'), '# Project instructions');
    expect(getAgentIntegrationState(tmpDir)).toBe('unreferenced');
  });

  it('returns "ok" when VAN-CLAUDE.AGENTS.md is referenced in AGENTS.md', () => {
    fs.writeFileSync(path.join(tmpDir, 'VAN-CLAUDE.AGENTS.md'), '# Agent instructions');
    fs.writeFileSync(path.join(tmpDir, 'AGENTS.md'), 'See VAN-CLAUDE.AGENTS.md for board control.');
    expect(getAgentIntegrationState(tmpDir)).toBe('ok');
  });

  it('returns "ok" when VAN-CLAUDE.AGENTS.md is referenced in CLAUDE.md', () => {
    fs.writeFileSync(path.join(tmpDir, 'VAN-CLAUDE.AGENTS.md'), '# Agent instructions');
    fs.writeFileSync(path.join(tmpDir, 'CLAUDE.md'), 'Include VAN-CLAUDE.AGENTS.md');
    expect(getAgentIntegrationState(tmpDir)).toBe('ok');
  });

  it('returns "ok" when referenced in CLAUDE.md even if AGENTS.md does not reference it', () => {
    fs.writeFileSync(path.join(tmpDir, 'VAN-CLAUDE.AGENTS.md'), '# Agent instructions');
    fs.writeFileSync(path.join(tmpDir, 'AGENTS.md'), '# Unrelated content');
    fs.writeFileSync(path.join(tmpDir, 'CLAUDE.md'), 'Reference: VAN-CLAUDE.AGENTS.md');
    expect(getAgentIntegrationState(tmpDir)).toBe('ok');
  });
});
