export interface Session {
  id: string;
  space: string;
  inSpace?: boolean;
  spaceName: string;
  machine: string;
  title: string;
  program: string;
  cwd: string;
  status: string;
  turn: number;
  seen: number;
  pinned: boolean;
  keep: boolean;
  parent?: string;
  created: number;
  activity?: number;
}
export interface Snapshot {
  terminals: Session[];
  machines: { name: string; state: string }[];
  programs: { id: string; name: string }[];
}
export interface Space {
  id: string;
  name: string;
  machine: string;
  cwd: string;
  cluster?: string;
  selected?: string;
  second?: string;
  vertical?: boolean;
  order?: string[];
  parked?: string[];
  ratio?: number;
}
export type Stream = (
  id: string,
  event: 'ready' | 'closed' | 'data',
  data: Uint8Array | string,
) => void;
interface Desktop {
  herdr: {
    filePath?(file: File): string;
    request<T = void>(action: string, p?: object): Promise<T>;
    input(id: string, action: string, value?: unknown): void;
    listen(callback: Stream, id?: string): () => void;
  };
  ai: { pickFolder(): Promise<string | null> };
}
export const desktop = (
  globalThis as unknown as Window & { electronAPI?: Desktop }
).electronAPI;
export const core = desktop?.herdr;
// Electron wraps main-process errors with the IPC channel and nested Error prefixes.
export function coreMessage(error: unknown) {
  const message = (
    error instanceof Error ? error.message : String(error)
  ).replace(
    /^(?:Error: )*(?:Error invoking remote method 'herdr:request': )?(?:Error: )*/,
    '',
  );
  if (message === 'Herdr Core disconnected')
    return 'Spaces lost its connection to Herdr Core.';
  return message || 'Could not connect to Herdr Core.';
}

export const retryDelay = (failures: number) =>
  Math.min(1500 * 2 ** failures, 30000);

export const keyFor = (t: Session) => t.id + ':' + t.created;
export function groupSpaces(saved: Space[], live: Session[]): Space[] {
  const grouped = new Map(saved.map((s) => [s.id, s]));
  for (const t of live)
    if (!grouped.has(t.space))
      grouped.set(t.space, {
        id: t.space,
        name: t.spaceName,
        machine: t.machine,
        cwd: t.cwd,
      });
  return [...grouped.values()];
}
export function status(t: Session) {
  if (['blocked', 'working', 'error'].includes(t.status)) return t.status;
  if (t.turn > t.seen) return 'done';
  return t.program === 'shell' ? 'live' : 'idle';
}
export function openSpaces(text?: string) {
  window.dispatchEvent(new CustomEvent('kanivet:spaces', { detail: text }));
}

export function resourceDraft(
  cluster: string,
  ref: { kind?: string; name?: string; namespace?: string },
) {
  return [
    'Use Kanivet MCP read-only. Verify the exact cluster with list_clusters, then call get_resource for the reference below. Summarize health and evidence. Ask before making changes.',
    'Cluster: ' + cluster,
    'Resource: ' +
      [ref.kind, ref.namespace, ref.name].filter(Boolean).join('/'),
  ].join('\n');
}
export const terminalDraft = (text: string) =>
  text.replace(/[\x00-\x1f\x7f-\x9f\u2028\u2029]/g, ' ');

// A missing terminal can result from an explicit exit, or a stale saved key.
// Never re-open parked sessions implicitly.
export function primarySession(space: Space | undefined, visible: Session[]) {
  return (
    visible.find((t) => keyFor(t) === space?.selected) ??
    visible.find((t) => keyFor(t) === space?.second) ??
    visible[0]
  );
}
// Alert on the agent's reported state, not the unread badge. Core's turn
// counter and the shared seen label can change independently of the report.
export function attention(before: Session | undefined, now: Session) {
  if (
    now.program === 'shell' ||
    now.parent ||
    now.inSpace === false ||
    (before && keyFor(before) !== keyFor(now))
  )
    return;
  const needsInput = (state?: string) =>
    state === 'blocked' || state === 'error';
  if (needsInput(now.status))
    return needsInput(before?.status) ? undefined : 'attention';
  if (
    now.status &&
    now.status !== 'working' &&
    (before?.status === 'working' || needsInput(before?.status))
  )
    return 'ready';
}
