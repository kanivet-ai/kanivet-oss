import { useEffect } from 'react';
import { notifyApp } from '../../services/appNotifications';
import { core, attention, keyFor, type Snapshot, type Session } from './bridge';
import { getPreferences, playChime, usePreferences } from './preferences';

let previous: Map<string, Session> | undefined;

// A split can show two agents. An expanded repository or cluster view can
// cover both while keeping their terminal components mounted.
function watching(key: string) {
  if (document.hidden || !document.hasFocus()) return false;
  const pane = document.querySelector<HTMLElement>(
    '[data-session-key="' + CSS.escape(key) + '"]',
  );
  if (!pane) return false;
  const { left, top, width, height } = pane.getBoundingClientRect();
  return (
    width > 0 &&
    height > 0 &&
    pane.contains(document.elementFromPoint(left + width / 2, top + height / 2))
  );
}

export async function observeAgents(terminals: Session[]) {
  const before = previous;
  previous = new Map(terminals.map((t) => [keyFor(t), t]));
  if (!before) return;
  const prefs = getPreferences();
  const sounds = new Map<string, 'ready' | 'attention'>();
  for (const t of terminals) {
    const key = keyFor(t);
    const event = attention(before.get(key), t);
    if (!event || (event === 'ready' && watching(key))) continue;
    if (prefs.chime && prefs.volume) sounds.set(t.id, event);
    if (prefs.alerts)
      notifyApp(
        'spaces-' + key,
        {
          type: event === 'ready' ? 'success' : 'warning',
          message:
            event === 'ready'
              ? 'An agent finished in Spaces'
              : 'An agent needs attention in Spaces',
        },
        { backgroundOnly: true, cooldownMs: 10000 },
      );
  }
  if (!sounds.size) return;
  // Herdr owns the shared tabs it can sound. Coalesce only the remaining
  // events, so an unrelated local agent still gets through in the same poll.
  const owners = await core
    ?.request<string[]>('herdrSoundOwners')
    .catch(() => []);
  for (const id of owners || []) sounds.delete(id);
  if (sounds.size && getPreferences().chime)
    await playChime([...sounds.values()].includes('attention'));
}
// Keep the previous turn across view changes. Never start Core just because
// a user who has never opened Spaces launched the cluster browser.
export function useBackgroundAgents(open: boolean) {
  const { alerts, chime } = usePreferences();
  useEffect(() => {
    if (open || !core || (!alerts && !chime) || !previous) return;
    let alive = true,
      timer: number;
    async function check() {
      try {
        const snapshot = await core!.request<Snapshot>('list');
        if (alive) void observeAgents(snapshot.terminals);
      } catch {
        /* A stopped Core will be reported when Spaces opens. */
      }
      if (alive) timer = window.setTimeout(check, 2500);
    }
    void check();
    return () => {
      alive = false;
      clearTimeout(timer);
    };
  }, [open, alerts, chime]);
}
