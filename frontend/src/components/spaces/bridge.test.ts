import { describe, it, expect } from 'vitest';
import {
  coreMessage,
  retryDelay,
  resourceDraft,
  terminalDraft,
  groupSpaces,
  keyFor,
  status,
  type Session,
} from './bridge';
const agent: Session = {
  id: 't1',
  space: 'alpha',
  spaceName: 'Alpha',
  machine: 'dev',
  cwd: '/src',
  title: 'Review',
  program: 'codex',
  status: 'idle',
  turn: 3,
  seen: 2,
  pinned: false,
  keep: true,
  created: 7,
};
describe('Herdr space restoration', () => {
  it('merges core spaces once and preserves local folder and cluster links', () => {
    const existing = {
      id: 'beta',
      name: 'Beta',
      machine: '',
      cwd: '/app',
      cluster: 'lab',
    };
    expect(
      groupSpaces(
        [existing],
        [agent, { ...agent, id: 't2' }, { ...agent, id: 't3', space: 'beta' }],
      ),
    ).toEqual([
      existing,
      { id: 'alpha', name: 'Alpha', machine: 'dev', cwd: '/src' },
    ]);
  });
  it('does not restore a new process with a recycled address', () => {
    expect(keyFor(agent)).not.toBe(keyFor({ ...agent, created: 9 }));
  });
  it('shows unread turns behind working and blocked status', () => {
    expect(status(agent)).toBe('done');
    expect(status({ ...agent, seen: 3 })).toBe('idle');
    expect(status({ ...agent, status: 'working' })).toBe('working');
    expect(status({ ...agent, status: 'blocked' })).toBe('blocked');
  });
});
it('limits resource drafts to the intended reference and strips terminal control sequences', () => {
  const resource = {
    name: 'web',
    kind: 'Deployment',
    namespace: 'public',
    secret: 'private',
  };
  const draft = resourceDraft('sandbox', resource);
  expect(draft).toContain('Deployment/public/web');
  expect(draft).not.toContain('private');
  expect(terminalDraft(draft + '\r\n\x1b[201~\u009b\u2028')).not.toMatch(
    /[\r\n\x1b\u009b\u2028]/,
  );
});

import { attention, primarySession } from './bridge';
import { normalize } from './preferences';
it('restores a surviving pane and respects the visible list', () => {
  const first = { ...agent, id: 't2' },
    second = { ...agent, id: 't3' };
  const space = {
    id: 'a',
    name: 'A',
    machine: '',
    cwd: '',
    selected: 'retired',
    second: keyFor(second),
  };
  expect(primarySession(space, [first, second])).toBe(second);
  expect(primarySession(space, [first])).toBe(first);
  expect(primarySession(space, [])).toBeUndefined();
});
describe('Herdr attention transitions', () => {
  const working = { ...agent, status: 'working' };
  const done = { ...agent, status: 'done', seen: 3 };
  const blocked = { ...agent, status: 'blocked' };
  const error = { ...agent, status: 'error' };
  it('only announces a reported transition out of a busy state', () => {
    for (const from of [working, blocked, error]) {
      expect(attention(from, done)).toBe('ready');
      expect(attention(from, agent)).toBe('ready');
      expect(attention(from, { ...agent, status: '' })).toBeUndefined();
      expect(attention(from, working)).toBeUndefined();
    }
    expect(attention(undefined, done)).toBeUndefined();
    expect(attention(done, done)).toBeUndefined();
    expect(attention(done, { ...done, turn: 4, seen: 4 })).toBeUndefined();
    expect(attention(agent, { ...agent, turn: 4 })).toBeUndefined();
  });
  it('groups blocked and error into one request for input', () => {
    for (const state of [blocked, error]) {
      expect(attention(working, state)).toBe('attention');
      expect(attention(undefined, state)).toBe('attention');
      expect(attention(done, state)).toBe('attention');
      expect(attention(blocked, state)).toBeUndefined();
      expect(attention(error, state)).toBeUndefined();
    }
  });
  it('skips subagents, unrelated terminals, shells and recycled addresses', () => {
    for (const value of [done, blocked])
      for (const extra of [
        { parent: 't2' },
        { inSpace: false },
        { program: 'shell' },
        { created: 8 },
      ]) {
        expect(attention(working, { ...value, ...extra })).toBeUndefined();
      }
  });
});
it('validates persisted terminal settings', () => {
  expect(
    normalize({ scrollSpeed: 0, volume: 300, fontSize: NaN }),
  ).toMatchObject({ scrollSpeed: 0.25, volume: 100, fontSize: 14 });
});

describe('Spaces reconnection', () => {
  it('removes Electron transport noise without losing the actionable message', () => {
    const prefix = "Error invoking remote method 'herdr:request': Error: ";
    expect(coreMessage(new Error(prefix + 'Herdr Core disconnected'))).toBe(
      'Spaces lost its connection to Herdr Core.',
    );
    expect(coreMessage('Error: ' + prefix + 'Check permissions.')).toBe(
      'Check permissions.',
    );
  });

  it('backs off after failures without giving up on longer outages', () => {
    expect([0, 1, 2, 4, 5, 100].map(retryDelay)).toEqual([
      1500, 3000, 6000, 24000, 30000, 30000,
    ]);
  });
});
