import { useEffect } from 'react';
import { notifyApp } from '../../services/appNotifications';
import { core, attention, keyFor, type Snapshot, type Session } from './bridge';
import { getPreferences, playChime, usePreferences } from './preferences';

let previous = new Map<string, Session>();
export function observeAgents(terminals: Session[]) {
  const prefs = getPreferences(),
    alerts = prefs.alerts;
  let sound: 'ready' | 'attention' | undefined;
  for (const t of terminals) {
    const key = keyFor(t),
      event = attention(previous.get(key), t);
    if (!event) continue;
    if (sound !== 'attention') sound = event;
    if (alerts)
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
  previous = new Map(terminals.map((t) => [keyFor(t), t]));
  if (sound && prefs.chime) return playChime(sound === 'attention');
}
// Keep the previous turn across view changes. Never start Core just because
// a user who has never opened Spaces launched the cluster browser.
export function useBackgroundAgents(open: boolean) {
  const { alerts, chime } = usePreferences();
  useEffect(() => {
    if (open || !core || (!alerts && !chime) || !previous.size) return;
    let alive = true,
      timer: number;
    async function check() {
      try {
        const snapshot = await core!.request<Snapshot>('list');
        if (alive) observeAgents(snapshot.terminals);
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
