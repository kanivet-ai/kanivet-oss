export interface AppNotice {
  type: 'success' | 'error' | 'info' | 'warning';
  message: string;
  duration?: number;
}

export interface NoticeRules {
  cooldownMs?: number;
  backgroundOnly?: boolean;
  ignoreGlobalGap?: boolean;
}

export const createNoticeGate = (deps: { now?: () => number; hasFocus?: () => boolean } = {}) => {
  const now = deps.now || (() => Date.now());
  const hasFocus = deps.hasFocus || (() => typeof document !== 'undefined' && document.hasFocus());
  const lastByKey = new Map<string, number>();
  let lastGlobal = -Infinity;
  return {
    allows(key: string, rules: NoticeRules = {}): boolean {
      if (rules.backgroundOnly && hasFocus()) return false;
      const t = now();
      const last = lastByKey.get(key);
      if (last !== undefined && t - last < (rules.cooldownMs ?? 60000)) return false;
      if (!rules.ignoreGlobalGap && t - lastGlobal < 4000) return false;
      lastByKey.set(key, t);
      if (!rules.ignoreGlobalGap) lastGlobal = t;
      if (lastByKey.size > 512) {
        for (const [k, v] of lastByKey) {
          if (t - v > 300000) lastByKey.delete(k);
        }
      }
      return true;
    },
  };
};

const gate = createNoticeGate();

export const notifyApp = (key: string, opts: AppNotice, rules?: NoticeRules) => {
  if (typeof window === 'undefined' || !gate.allows(key, rules)) return;
  if (rules?.backgroundOnly) {
    // Opt-in agent alerts use the OS notification center. The chime has its own setting.
    if (typeof Notification !== 'undefined' && Notification.permission === 'granted') {
      new Notification('Kanivet', { body: opts.message, tag: key, silent: true });
    }
    return;
  }
  window.dispatchEvent(new CustomEvent<AppNotice>('kanivet:notice', { detail: opts }));
};

export const notifyRolloutComplete = (name: string) =>
  notifyApp(
    `rollout:${name}`,
    { type: 'success', message: `${name} rolled out`, duration: 4000 },
    { cooldownMs: 120000 }
  );

export const notifyDrainComplete = (node: string, ok: boolean) =>
  notifyApp(
    `drain:${node}`,
    ok
      ? { type: 'success', message: `Node ${node} drained`, duration: 4500 }
      : { type: 'error', message: `Drain failed on ${node}`, duration: 5000 },
    { cooldownMs: 30000 }
  );
