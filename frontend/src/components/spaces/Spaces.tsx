import { change, usePreferences } from './preferences';
import LaunchMenu from './LaunchMenu';
import { ProgramIcon, shortPath } from './ProgramIcon';
import { parseClusterName } from '../../utils/clusterUtils';
import { observeAgents } from './agentAlerts';
import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type ReactNode,
} from 'react';
import {
  ArrowLeftIcon,
  PlusIcon,
  DesktopIcon,
  Cross2Icon,
  GearIcon,
  CommitIcon,
  FileIcon,
  DrawingPinIcon,
  ColumnsIcon,
  RowsIcon,
  ArchiveIcon,
  EyeOpenIcon,
  BellIcon,
  EnterFullScreenIcon,
  ExitFullScreenIcon,
  Link2Icon,
  LoopIcon,
  TrashIcon,
  Pencil2Icon,
  MagnifyingGlassIcon,
  LayersIcon,
} from '@radix-ui/react-icons';
import { useStore } from '../../store';
import {
  core,
  coreMessage,
  retryDelay,
  desktop,
  groupSpaces,
  primarySession,
  resourceDraft,
  terminalDraft,
  keyFor,
  status,
  type Session,
  type Snapshot,
  type Space,
} from './bridge';
import SessionPane from './SessionPane';
import Repository from './Repository';
import './Spaces.css';

const STORAGE = 'kanivet.spaces.v1';
function restore(): { spaces: Space[]; id: string } {
  try {
    const r = JSON.parse(localStorage.getItem(STORAGE) || 'null');
    if (
      Array.isArray(r?.spaces) &&
      r.spaces.every(
        (s: Space) =>
          typeof s?.id === 'string' &&
          typeof s.name === 'string' &&
          typeof s.cwd === 'string',
      )
    )
      return r;
  } catch {}
  return { spaces: [], id: '' };
}
function age(at: number) {
  const min = Math.max(0, Math.floor((Date.now() - at) / 60000));
  return min < 1
    ? '<1m'
    : min < 60
      ? min + 'm'
      : min < 1440
        ? Math.floor(min / 60) + 'h'
        : Math.floor(min / 1440) + 'd';
}
function shortTitle(t: Session) {
  return t.title.replace(/^[⠁-⣿]\s*/, '').split(' | ')[0] || t.title;
}
function Badge({ t }: { t: Session }) {
  return (
    <>
      <ProgramIcon program={t.program} />
      <span>{shortTitle(t)}</span>
      {t.pinned && <DrawingPinIcon />}
      {status(t) !== 'live' && (
        <i title={status(t)} className={'ks-dot ' + status(t)} />
      )}
    </>
  );
}
const empty: Snapshot = { terminals: [], machines: [], programs: [] };
type ClosePlan = { space: Space; whole: boolean; targets: Session[] };
type Panel = 'terminal' | 'files' | 'changes';
type Dialog =
  | 'actions'
  | 'launch'
  | 'create'
  | 'edit'
  | 'close'
  | 'rename'
  | 'context'
  | 'peek'
  | 'forget';
export default function Spaces({
  browse,
  setBrowse,
  inspector,
  evidence,
  clearEvidence,
}: {
  browse: boolean;
  setBrowse: (value: boolean) => void;
  inspector: ReactNode;
  evidence: string;
  clearEvidence: () => void;
}) {
  const [saved, save] = useState(restore);
  const lastSnapshot = useRef('');
  const [snapshot, setSnapshot] = useState(empty);
  const [error, fail] = useState('');
  const [issue, warn] = useState('');
  const [loaded, load] = useState(false);
  const [cycle, refresh] = useState(0);
  const [panel, show] = useState<Panel>('terminal');
  const prefs = usePreferences();
  const { alerts } = prefs;
  const [preview, setPreview] = useState('');
  const [templates, setTemplates] = useState<
    { name: string; description: string }[]
  >([]);
  const [dialog, open] = useState<Dialog | null>(null);
  const [ready, setReady] = useState<string[]>([]);
  const report = useCallback(
    (key: string, connected: boolean) =>
      setReady((old) =>
        connected
          ? [...old.filter((k) => k !== key), key]
          : old.filter((k) => k !== key),
      ),
    [],
  );
  const [query, filter] = useState('');
  const [showParked, expandParked] = useState(false);
  const [busy, wait] = useState(false);
  const [closingNow, setClosingNow] = useState(false);
  const [full, focus] = useState(false);
  const [right, inspect] = useState(false);
  const collapsed = useStore(
    (s) => s.getCurrentTabState()?.isDetailsPanelCollapsed,
  );
  const inspectorOpen =
    !!inspector && right && !collapsed && !full && panel === 'terminal';
  const anchor = useRef<HTMLElement | null>(null);
  const [folded, fold] = useState<string[]>([]);
  const [secondary, chooseSecond] = useState(false);
  const [split, splitNext] = useState(false);
  const [context, draft] = useState('');
  const [paste, setPaste] = useState<{ target: string; text: string }>();
  const [form, setForm] = useState<Space>({
    id: '',
    name: '',
    cwd: '',
    machine: '',
  });
  const [title, rename] = useState('');
  const [target, setTarget] = useState<Session>();
  const [closing, setClosing] = useState<ClosePlan>();
  const search = useRef<HTMLInputElement>(null);
  const cluster = useStore((s) => s.currentTab);
  const alias = useStore((s) =>
    cluster ? s.clusterAliases[cluster] : undefined,
  );
  const clusterName = cluster
    ? parseClusterName(cluster, alias).displayName
    : 'Clusters';
  const detail = useStore((s) => {
    const t = s.getCurrentTabState();
    return t?.detailTabs?.find((d) => d.id === t.activeDetailTab);
  });
  const tabs = useStore((s) => s.activeTabs);
  const spaces = groupSpaces(saved.spaces, snapshot.terminals);
  const space = spaces.find((x) => x.id === saved.id) || spaces[0];
  const sessions = snapshot.terminals.filter((t) => t.space === space?.id);
  const rank = (t: Session) => {
    const index = space?.order?.indexOf(keyFor(t)) ?? -1;
    return index < 0 ? Infinity : index;
  };
  function isOpen(t: Session) {
    const owner =
      t.space === space?.id ? space : spaces.find((s) => s.id === t.space);
    return (
      !owner?.parked?.includes(keyFor(t)) ||
      status(t) === 'blocked' ||
      status(t) === 'error'
    );
  }
  const visible = sessions.filter(isOpen).sort((a, b) => rank(a) - rank(b));
  const [menuKey, setMenuKey] = useState('');
  const menuSession = visible.find((t) => keyFor(t) === menuKey);
  useEffect(() => {
    if (dialog === 'actions' && !menuSession) open(null);
  }, [dialog, menuSession]);
  const first = primarySession(space, visible);
  const second =
    first && visible.find((t) => keyFor(t) === space?.second && t !== first);
  const active = secondary && second ? second : first;
  const matches = (value: string) =>
    value.toLowerCase().includes(query.toLowerCase());
  const agents = snapshot.terminals
    .filter(
      (t) =>
        t.program !== 'shell' &&
        matches([t.title, t.program, t.spaceName, t.cwd].join(' ')),
    )
    .sort(
      (a, b) =>
        Number(b.pinned) - Number(a.pinned) ||
        (b.activity || b.created) - (a.activity || a.created),
    );
  const matchesShell = (t: Session) =>
    t.program === 'shell' &&
    matches([t.title, t.id, t.spaceName, t.cwd].join(' '));
  const shells = (query ? snapshot.terminals.filter(isOpen) : visible).filter(
    matchesShell,
  );
  const parkedShells = (query ? snapshot.terminals : sessions).filter(
    (t) => matchesShell(t) && !isOpen(t),
  );
  useEffect(() => {
    expandParked(!!query);
  }, [space?.id, query, parkedShells.length]);
  useEffect(() => {
    if (loaded) void observeAgents(snapshot.terminals);
  }, [loaded, snapshot]);
  useEffect(() => {
    if (dialog !== 'launch' || space?.machine) return;
    let alive = true;
    core?.request<{ name: string; description: string }[]>('templates').then(
      (items) => {
        if (alive) setTemplates(items);
      },
      () => {
        if (alive) setTemplates([]);
      },
    );
    return () => {
      alive = false;
    };
  }, [dialog, space?.machine]);
  useEffect(() => {
    if (dialog !== 'peek' || !target) return;
    let alive = true;
    setPreview('Reading current screen…');
    core?.request<string>('peek', { terminal: target.id }).then(
      (text) => {
        if (alive) setPreview(text);
      },
      (e) => {
        if (alive) setPreview(String(e));
      },
    );
    return () => {
      alive = false;
      setPreview('');
    };
  }, [dialog, target]);
  useEffect(() => {
    if (!core || closingNow) return;
    let alive = true,
      timer: number;
    let failures = 0;
    async function poll() {
      try {
        const r = await core!.request<Snapshot>('list');
        if (alive) {
          const json = Math.floor(Date.now() / 60000) + JSON.stringify(r);
          if (lastSnapshot.current !== json) {
            lastSnapshot.current = json;
            setSnapshot(r);
          }
          failures = 0;
          fail('');
          load(true);
        }
      } catch (e) {
        if (alive) {
          fail(coreMessage(e));
          timer = window.setTimeout(poll, retryDelay(failures++));
        }
        return;
      }
      if (alive) timer = window.setTimeout(poll, document.hidden ? 2500 : 1000);
    }
    void poll();
    return () => {
      alive = false;
      clearTimeout(timer);
    };
  }, [cycle, closingNow]);
  useEffect(() => {
    try {
      localStorage.setItem(STORAGE, JSON.stringify(saved));
    } catch {
      warn('Could not save this layout.');
    }
  }, [saved]);
  useEffect(() => {
    if (evidence) {
      setBrowse(false);
      inspect(true);
      show('terminal');
      filter('');
      draft(evidence);
      open('context');
      clearEvidence();
    }
  }, [evidence, clearEvidence, setBrowse]);
  useEffect(() => {
    const keys = (e: KeyboardEvent) => {
      if (!browse && !dialog && (e.metaKey || (e.ctrlKey && e.shiftKey))) {
        const key = e.key.toLowerCase();
        let handled = true;
        if (key === 't') space ? run('shell') : create();
        else if (key === 'd' && first) start(true);
        else if (key === 'k') {
          focus(false);
          requestAnimationFrame(() => search.current?.focus());
        } else if (key === 'w' && active && panel === 'terminal')
          requestClose(active);
        else if (key === 'w' && panel !== 'terminal') show('terminal');
        else if (/^[1-9]$/.test(key) && visible[Number(key) - 1])
          select(visible[Number(key) - 1]);
        else handled = false;
        if (handled) {
          e.preventDefault();
          e.stopImmediatePropagation();
          return;
        }
      }
      if (e.key === 'Escape' && dialog) {
        if (!closingNow) open(null);
        e.preventDefault();
        e.stopPropagation();
      }
    };
    window.addEventListener('keydown', keys, true);
    return () => window.removeEventListener('keydown', keys, true);
  });
  const strip = useRef<HTMLDivElement>(null);
  const sidebar = useRef<HTMLElement>(null);
  const activeGroup =
    active && (prefs.groupBySpace ? active.space : status(active));
  useEffect(() => {
    if (activeGroup)
      fold((old) =>
        old.includes(activeGroup) ? old.filter((x) => x !== activeGroup) : old,
      );
  }, [active?.id, activeGroup]);
  useEffect(() => {
    if (!query && !browse)
      sidebar.current
        ?.querySelectorAll('.chosen')
        .forEach((el) => el.scrollIntoView({ block: 'nearest' }));
  }, [active?.id, activeGroup, space?.id, folded, full, browse, query]);
  useEffect(() => {
    strip.current
      ?.querySelector('.on')
      ?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  }, [active?.id, panel, browse, full]);
  const seen = useRef('');
  useEffect(() => {
    if (
      !active ||
      browse ||
      panel !== 'terminal' ||
      !core ||
      !ready.includes(keyFor(active)) ||
      active.seen >= active.turn ||
      dialog
    )
      return;
    const token = keyFor(active) + '/' + active.turn;
    const mark = () => {
      if (document.hasFocus() && !document.hidden && seen.current !== token) {
        seen.current = token;
        void core
          ?.request('label', {
            terminal: active.id,
            key: 'herdr.seen',
            value: String(active.turn),
          })
          .catch((e) => warn(coreMessage(e)));
      }
    };
    mark();
    window.addEventListener('focus', mark);
    return () => window.removeEventListener('focus', mark);
  }, [active, panel, dialog, ready, browse]);
  function update(next: Space) {
    save((prev) => {
      const current = groupSpaces(prev.spaces, snapshot.terminals);
      return {
        id: next.id,
        spaces: current.some((s) => s.id === next.id)
          ? current.map((s) => (s.id === next.id ? next : s))
          : [...current, next],
      };
    });
  }
  function selectSpace(next: Space, reviewing = false) {
    if (
      next.id === space?.id &&
      active &&
      !browse &&
      !reviewing &&
      next.selected === space.selected
    )
      requestAnimationFrame(() =>
        document
          .querySelector<HTMLTextAreaElement>(
            '.ks-pane.is-focused .xterm textarea',
          )
          ?.focus(),
      );
    setBrowse(false);
    chooseSecond(false);
    update(next);
    show('terminal');
    filter('');
    open(null);
    setPaste(undefined);
    if (!reviewing && next.cluster && tabs.some((t) => t.id === next.cluster))
      useStore.getState().setCurrentTab(next.cluster);
  }
  function select(t: Session, asSplit = false, reviewing = false) {
    setBrowse(false);
    if (active === t && !browse)
      requestAnimationFrame(() =>
        document
          .querySelector<HTMLTextAreaElement>(
            '.ks-pane.is-focused .xterm textarea',
          )
          ?.focus(),
      );
    const base = spaces.find((s) => s.id === t.space) || space;
    const id = keyFor(t);
    const parked = base.parked?.filter((k) => k !== id);
    if (asSplit && first && first !== t && base.id === space.id) {
      update({ ...space, selected: keyFor(first), second: id, parked });
      chooseSecond(true);
    } else if (base.id === space.id && second === t) chooseSecond(true);
    else if (base.id === space.id && first === t) chooseSecond(false);
    else
      selectSpace(
        {
          ...base,
          selected: id,
          parked,
          second: base.second === id ? undefined : base.second,
        },
        reviewing,
      );
    show('terminal');
    filter('');
    open(reviewing ? 'context' : null);
    setPaste(undefined);
  }
  function removeTab(t: Session, park: boolean) {
    const key = keyFor(t);
    const parked = (space.parked || []).filter((id) => id !== key);
    if (park) parked.push(key);
    const next = { ...space, parked };
    if (!park) next.order = space.order?.filter((id) => id !== key);
    if (t === first || t === second) {
      const neighbor =
        t === first
          ? second ||
            visible[visible.indexOf(t) + 1] ||
            visible[visible.indexOf(t) - 1]
          : first;
      next.selected = neighbor && keyFor(neighbor);
      next.second = undefined;
      chooseSecond(false);
    }
    update(next);
  }
  function requestClose(t?: Session, onlyProgram = false) {
    if (busy || !space || !sessions.length) return;
    warn('');
    const plan =
      t && (visible.length > 1 || (onlyProgram && sessions.length > 1))
        ? { space, whole: false, targets: [t] }
        : { space, whole: true, targets: sessions };
    setClosing(plan);
    if (plan.targets.some((item) => item.program !== 'shell')) open('close');
    else void closeSessions(plan, false);
  }
  async function closeSessions(plan: ClosePlan, confirmed: boolean) {
    if (busy) return;
    wait(true);
    setClosingNow(true);
    warn('');
    try {
      if ((await endSessions(plan, confirmed)) === false) open('close');
      else open(null);
    } catch (e) {
      warn(String(e));
    } finally {
      wait(false);
      setClosingNow(false);
      refresh((n) => n + 1);
    }
  }
  async function endSessions(closing: ClosePlan, confirmed: boolean) {
    const { targets, whole } = closing;
    const keys = new Set(targets.map(keyFor));
    const before = await core!.request<Snapshot>('list');
    const live = before.terminals.filter((t) => t.space === closing.space.id);
    if (
      space?.id !== closing.space.id ||
      (whole && live.length !== keys.size) ||
      live.filter((t) => keys.has(keyFor(t))).length !== keys.size
    )
      throw Error(
        'Sessions changed. Cancel and review the tabs before closing.',
      );

    const identity = (t: Session) => ({
      terminal: t.id,
      created: t.created,
      space: t.space,
    });
    // Check the whole set (including parked tabs) before ending any shell.
    if (!confirmed && targets.length > 1) {
      for (const t of targets) {
        if (!(await core!.request<boolean>('idle', identity(t)))) return false;
      }
    }
    for (const [i, t] of targets.entries()) {
      if (confirmed) await core!.request('kill', identity(t));
      else if (!(await core!.request<boolean>('closeIdle', identity(t)))) {
        // A job may have started since the group check.
        setClosing({ ...closing, targets: targets.slice(i) });
        return false;
      }
      // Core confirmed exit. Do not leave a stale row if the next list fails.
      lastSnapshot.current = '';
      setSnapshot((prev) => ({
        ...prev,
        terminals: prev.terminals.filter((item) => keyFor(item) !== keyFor(t)),
      }));
    }

    if (!whole) {
      const tab = sessions.find((t) => keys.has(keyFor(t)));
      if (tab) removeTab(tab, false);
      return;
    }

    const after = await core!.request<Snapshot>('list');
    setSnapshot(after);
    const remaining = after.terminals.filter(
      (t) => t.space === closing.space.id,
    );
    if (remaining.some((t) => keys.has(keyFor(t))))
      throw Error(
        'A session is still running. Check the tabs before retrying.',
      );
    if (!remaining.length) {
      const others = spaces.filter((s) => s.id !== space.id);
      const neighbor =
        others[spaces.indexOf(space)] || others[others.length - 1];
      save({ spaces: others, id: neighbor?.id || '' });
      chooseSecond(false);
      show('terminal');
      filter('');
      if (!neighbor) focus(false);
    }
  }
  function create(edit = false) {
    setForm(
      edit
        ? space
        : {
            id: crypto.randomUUID(),
            name: '',
            machine: '',
            cwd: '',
            cluster: cluster || undefined,
          },
    );
    open(edit ? 'edit' : 'create');
  }
  async function action(fn: () => Promise<void>) {
    if (busy) return;
    wait(true);
    warn('');
    try {
      await fn();
      open(null);
      refresh((n) => n + 1);
    } catch (e) {
      warn(coreMessage(e));
    } finally {
      wait(false);
    }
  }
  function run(
    program: string,
    side = false,
    template = false,
    folder?: string,
  ) {
    if (!space) {
      create();
      return;
    }
    void action(async () => {
      const t = await core!.request<Session>('run', {
        space: space.id,
        name: space.name,
        machine: space.machine,
        cwd:
          folder ||
          (active?.machine === space.machine && active.cwd) ||
          space.cwd,
        program,
        keep: prefs.keep,
        template,
      });
      setSnapshot((old) => ({
        ...old,
        terminals: [...old.terminals.filter((x) => x.id !== t.id), t],
      }));
      lastSnapshot.current = '';
      const order = visible.map(keyFor);
      order.splice(
        active ? order.indexOf(keyFor(active)) + 1 : order.length,
        0,
        keyFor(t),
      );
      if (side && first) {
        update({ ...space, selected: keyFor(first), order, second: keyFor(t) });
        chooseSecond(true);
      } else
        selectSpace({
          ...space,
          order,
          selected: keyFor(t),
          second: undefined,
        });
      show('terminal');
    });
  }
  function label(t: Session, key: string, value: string) {
    void action(() => core!.request('label', { terminal: t.id, key, value }));
  }
  function sessionButton(t: Session) {
    return (
      <div className="ks-session" key={keyFor(t)}>
        <button
          title={
            t.program + ' · ' + t.spaceName + ' · ' + status(t) + ' · ' + t.cwd
          }
          className={'ks-entry ' + (active === t && !browse ? 'chosen' : '')}
          aria-pressed={active === t && !browse}
          onClick={() => select(t)}
        >
          <ProgramIcon program={t.program} />
          <span>
            {t.program === 'shell' ? (
              shortTitle(t)
            ) : (
              <>
                <b>
                  {spaces.find((x) => x.id === t.space)?.name || t.spaceName}
                </b>{' '}
                · {shortTitle(t)}
              </>
            )}
          </span>
          {t.program === 'shell' ? (
            <>
              <small title={t.cwd}>{shortPath(t.cwd).split('/').pop()}</small>
              <small className="ks-id">{t.id}</small>
            </>
          ) : (
            <>
              <small>{age(t.activity || t.created)}</small>
              <i title={status(t)} className={'ks-dot ' + status(t)} />
            </>
          )}
        </button>
        <div className="ks-session-actions">
          <button
            title={'Preview ' + t.title}
            onClick={() => {
              setTarget(t);
              open('peek');
            }}
          >
            <EyeOpenIcon />
          </button>
          {t.program === 'shell' && t.space === space?.id && (
            <button
              title={'Close terminal ' + t.id}
              aria-label={'Close terminal ' + t.id}
              disabled={busy}
              onClick={() => requestClose(t, true)}
            >
              <Cross2Icon />
            </button>
          )}
        </div>
      </div>
    );
  }
  function popup(kind: 'actions' | 'launch', element?: HTMLElement) {
    anchor.current =
      element ||
      strip.current?.parentElement?.querySelector<HTMLButtonElement>(
        '.ks-plus',
      ) ||
      null;
    open(kind);
  }
  function start(side = false, element?: HTMLElement) {
    splitNext(side);
    popup('launch', element);
  }
  function resource() {
    const item = detail?.item,
      m = item?.metadata || item;
    draft(
      resourceDraft(detail?.cluster || cluster || '', {
        kind: item?.kind || detail?.resource?.kind,
        namespace: m?.namespace,
        name: m?.name || detail?.title,
      }),
    );
    open('context');
  }
  const currentSpace = space?.name || 'Spaces';
  const returnLabel = active
    ? 'Back to ' + shortTitle(active)
    : 'Back to ' + currentSpace;
  const sheet = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const el = sheet.current;
    if (!el) return;
    if (!dialog) {
      el.close();
      return;
    }
    if (!el.open) el.showModal();
    el.scrollTop = 0;
    if (dialog !== 'launch' && dialog !== 'actions') {
      el.querySelector<HTMLElement>('input, textarea')?.focus();
      el.style.left = el.style.top = '';
      return;
    }
    function position() {
      const r = anchor.current?.getBoundingClientRect();
      if (!el || !r) return;
      el.style.left =
        Math.max(6, Math.min(r.left, innerWidth - el.offsetWidth - 8)) + 'px';
      el.style.top =
        Math.max(6, Math.min(r.bottom + 4, innerHeight - el.offsetHeight - 8)) +
        'px';
    }
    position();
    el.querySelector<HTMLButtonElement>(
      ':scope > button:not(:disabled), .ks-actions button:not(:disabled)',
    )?.focus();
    const observer = new ResizeObserver(position);
    observer.observe(el);
    window.addEventListener('resize', position);
    return () => {
      observer.disconnect();
      window.removeEventListener('resize', position);
    };
  }, [dialog]);
  return (
    <>
      <div className={browse ? 'ks ks-browse' : 'ks'}>
        {(!full || browse) && (
          <nav ref={sidebar} className="ks-sidebar">
            <div className="ks-line ks-search">
              <MagnifyingGlassIcon />
              <input
                ref={search}
                placeholder="Find agent or space"
                aria-label="Find agent or space"
                value={query}
                onChange={(e) => filter(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === 'Enter') {
                    const t =
                      shells.find((t) => t.id === query.trim()) ||
                      agents[0] ||
                      shells[0];
                    const match = spaces.find((s) => matches(s.name));
                    if (
                      match &&
                      match.name.toLowerCase() === query.toLowerCase()
                    )
                      selectSpace(match);
                    else if (t) select(t);
                    else if (match) selectSpace(match);
                  }
                  if (e.key === 'Escape') filter('');
                }}
              />
            </div>
            <div className="ks-line ks-label">
              <span>Spaces</span>
              <button title="New space" onClick={() => create()}>
                <PlusIcon />
              </button>
            </div>
            <div className="ks-spaces">
              {spaces
                .filter((s) => matches(s.name))
                .map((s) => (
                  <button
                    className={'ks-entry ' + (s === space ? 'chosen' : '')}
                    key={s.id}
                    draggable
                    onDragStart={(e) =>
                      e.dataTransfer.setData(
                        'application/x-kanivet-space',
                        s.id,
                      )
                    }
                    onDragOver={(e) => e.preventDefault()}
                    onDrop={(e) => {
                      const from = spaces.findIndex(
                        (x) =>
                          x.id ===
                          e.dataTransfer.getData('application/x-kanivet-space'),
                      );
                      if (from < 0) return;
                      const ordered = spaces.slice();
                      ordered.splice(
                        spaces.indexOf(s),
                        0,
                        ...ordered.splice(from, 1),
                      );
                      save({ spaces: ordered, id: space.id });
                    }}
                    aria-pressed={s === space}
                    onClick={() => selectSpace(s)}
                    title={s.cwd}
                  >
                    <i
                      className="ks-square"
                      style={{
                        background: [
                          'var(--blue)',
                          'var(--purple)',
                          'var(--orange)',
                          'var(--green)',
                        ][spaces.indexOf(s) % 4],
                      }}
                    />
                    <span>{s.name}</span>
                    <small>
                      {shortPath(s.cwd).split('/').pop() !== s.name
                        ? shortPath(s.cwd).split('/').pop()
                        : ''}
                    </small>
                  </button>
                ))}
            </div>
            <div className="ks-line ks-label">
              <span>Agents　{agents.length}</span>
              <button
                title={
                  alerts
                    ? 'Mute background agent alerts'
                    : 'Enable background agent alerts'
                }
                aria-pressed={alerts}
                onClick={() => change({ alerts: !alerts })}
              >
                <BellIcon color={alerts ? 'var(--blue)' : 'currentColor'} />
              </button>
              <button
                title="Start agent"
                onClick={(e) =>
                  space ? start(false, e.currentTarget) : create()
                }
              >
                <PlusIcon />
              </button>
            </div>
            <div className="ks-agents">
              {(prefs.groupBySpace
                ? spaces.map((s) => s.id)
                : ['blocked', 'error', 'working', 'done', 'idle']
              ).map((state) => {
                const items = agents.filter(
                  (t) => (prefs.groupBySpace ? t.space : status(t)) === state,
                );
                if (!items.length) return null;
                const closed = !query && folded.includes(state);
                return (
                  <div key={state}>
                    <button
                      className={
                        'ks-group ' + (prefs.groupBySpace ? '' : state)
                      }
                      aria-expanded={!closed}
                      onClick={() =>
                        fold((old) =>
                          old.includes(state)
                            ? old.filter((x) => x !== state)
                            : [...old, state],
                        )
                      }
                    >
                      {prefs.groupBySpace
                        ? spaces.find((s) => s.id === state)?.name
                        : state === 'blocked'
                          ? 'Needs input'
                          : state[0].toUpperCase() + state.slice(1)}
                      {' '}
                      {items.length}
                      <span>{closed ? '›' : '⌄'}</span>
                    </button>
                    {!closed && items.map(sessionButton)}
                  </div>
                );
              })}
              {!agents.length && (
                <small>{loaded ? 'No matching agents' : 'Connecting…'}</small>
              )}
            </div>
            <div className="ks-line ks-label">
              <span>Terminals</span>
              <button
                disabled={busy}
                title="New shell"
                onClick={() => run('shell')}
              >
                <PlusIcon />
              </button>
            </div>
            <div className="ks-shells">
              {shells.map(sessionButton)}
              {parkedShells.length > 0 && (
                <div className="ks-parked">
                  <button
                    className="ks-group"
                    aria-expanded={showParked}
                    onClick={() => expandParked(!showParked)}
                  >
                    Parked · {parkedShells.length}
                    <span>{showParked ? '⌄' : '›'}</span>
                  </button>
                  {showParked && parkedShells.map(sessionButton)}
                </div>
              )}
              {!shells.length && !parkedShells.length && (
                <small style={{ padding: '0 8px' }}>
                  {query
                    ? 'No matching terminals'
                    : 'No terminals in this space'}
                </small>
              )}
            </div>
            <div className="ks-bottom">
              <button
                title={browse ? returnLabel : space?.machine || 'This computer'}
                disabled={!browse && !space}
                onClick={(e) =>
                  browse ? setBrowse(false) : start(false, e.currentTarget)
                }
              >
                {browse ? <ArrowLeftIcon /> : <DesktopIcon />}
                <span>
                  {browse ? returnLabel : space?.machine || 'This computer'}
                </span>
              </button>
              {space && (
                <button title="Edit space" onClick={() => create(true)}>
                  <Pencil2Icon />
                </button>
              )}
              <button
                title="Spaces settings"
                onClick={() =>
                  window.dispatchEvent(new Event('kanivet:space-settings'))
                }
              >
                <GearIcon />
              </button>
            </div>
          </nav>
        )}
        {/* Preserve the live viewer, scrollback and split while browsing. */}
        <section className="ks-center">
          <div className="ks-line ks-bar">
            <div
              className="ks-strip"
              ref={strip}
              onWheel={(e) => {
                if (Math.abs(e.deltaY) > Math.abs(e.deltaX))
                  e.currentTarget.scrollLeft += e.deltaY;
              }}
            >
              {visible.map((t) => (
                <div
                  className={'ks-tab ' + (t === active ? 'on' : '')}
                  key={keyFor(t)}
                  onContextMenu={(e) => {
                    e.preventDefault();
                    e.stopPropagation();
                    setMenuKey(keyFor(t));
                    popup('actions', e.currentTarget);
                  }}
                >
                  <button
                    title={t.title + ' · ' + t.id + ' · ' + t.cwd}
                    draggable
                    onDragStart={(e) =>
                      e.dataTransfer.setData(
                        'application/x-kanivet-terminal',
                        keyFor(t),
                      )
                    }
                    onDragOver={(e) => e.preventDefault()}
                    onDrop={(e) => {
                      const order = visible.map(keyFor);
                      const from = order.indexOf(
                        e.dataTransfer.getData(
                          'application/x-kanivet-terminal',
                        ),
                      );
                      if (from < 0) return;
                      order.splice(
                        visible.indexOf(t),
                        0,
                        ...order.splice(from, 1),
                      );
                      update({ ...space, order });
                    }}
                    aria-pressed={t === active}
                    onAuxClick={(e) => {
                      if (e.button === 1) requestClose(t);
                    }}
                    onClick={() => select(t)}
                  >
                    <Badge t={t} />
                  </button>
                  <button
                    title={'Close ' + t.title}
                    aria-label={'Close ' + t.title}
                    className="ks-close"
                    onClick={() => requestClose(t)}
                  >
                    <Cross2Icon />
                  </button>
                </div>
              ))}
            </div>
            <button
              className="ks-plus"
              title="New tab"
              aria-haspopup="dialog"
              onClick={(e) =>
                space ? start(false, e.currentTarget) : create()
              }
            >
              <PlusIcon />
            </button>
            <span />
            {space && (
              <>
                <button
                  title="Files"
                  aria-label="Files"
                  className={panel === 'files' ? 'on' : ''}
                  aria-pressed={panel === 'files'}
                  onClick={() => show(panel === 'files' ? 'terminal' : 'files')}
                >
                  <FileIcon /> <span className="ks-caption">Files</span>
                </button>
                <button
                  title="Changes"
                  aria-label="Changes"
                  className={panel === 'changes' ? 'on' : ''}
                  aria-pressed={panel === 'changes'}
                  onClick={() =>
                    show(panel === 'changes' ? 'terminal' : 'changes')
                  }
                >
                  <CommitIcon /> <span className="ks-caption">Changes</span>
                </button>
              </>
            )}
            {inspector && !full && (
              <button
                title="Kubernetes inspector"
                aria-pressed={inspectorOpen}
                className={inspectorOpen ? 'on' : ''}
                onClick={() => {
                  if (!inspectorOpen) {
                    useStore.getState().setDetailsPanelCollapsed(false);
                    show('terminal');
                  }
                  inspect(!inspectorOpen);
                }}
              >
                <LayersIcon />
              </button>
            )}
            <button title="Toggle focus mode" onClick={() => focus(!full)}>
              {full ? <ExitFullScreenIcon /> : <EnterFullScreenIcon />}
            </button>
          </div>
          {(issue || error) && (
            <div role="alert" className="ks-line ks-warning">
              <span>{issue || error}</span>
              <button
                onClick={() => {
                  warn('');
                  refresh((n) => n + 1);
                }}
              >
                {issue ? 'Dismiss' : 'Retry now'}
              </button>
            </div>
          )}
          <div className="ks-work">
            {!core ? (
              <div className="ks-empty">
                Open the Kanivet desktop app to use Spaces.
              </div>
            ) : !loaded ? (
              <div className="ks-empty">
                {error
                  ? 'Reconnecting to sessions…'
                  : 'Connecting to sessions…'}
              </div>
            ) : !space ? (
              <div className="ks-empty">
                <h2>Start a workspace</h2>
                <p>
                  Choose a project folder and a machine for your shells and
                  agents.
                </p>
                <button className="ks-primary" onClick={() => create()}>
                  New space
                </button>
              </div>
            ) : first ? (
              <div
                className={'ks-panes ' + (space.vertical ? 'vertical' : '')}
                style={
                  second
                    ? {
                        display: 'grid',
                        [space.vertical
                          ? 'gridTemplateRows'
                          : 'gridTemplateColumns']:
                          `minmax(0,${space.ratio || 50}fr) minmax(0,${100 - (space.ratio || 50)}fr)`,
                      }
                    : undefined
                }
              >
                {second && (
                  <div
                    role="separator"
                    aria-orientation={
                      space.vertical ? 'horizontal' : 'vertical'
                    }
                    tabIndex={0}
                    className="ks-divider"
                    aria-label="Split ratio"
                    aria-valuenow={space.ratio || 50}
                    aria-valuemin={20}
                    aria-valuemax={80}
                    onPointerDown={(e) =>
                      e.currentTarget.setPointerCapture(e.pointerId)
                    }
                    onPointerMove={(e) => {
                      if (!e.currentTarget.hasPointerCapture(e.pointerId))
                        return;
                      const box =
                        e.currentTarget.parentElement!.getBoundingClientRect();
                      const fraction = space.vertical
                        ? (e.clientY - box.top) / box.height
                        : (e.clientX - box.left) / box.width;
                      update({
                        ...space,
                        ratio: Math.round(
                          Math.max(20, Math.min(80, 100 * fraction)),
                        ),
                      });
                    }}
                    onKeyDown={(e) => {
                      if (!e.key.startsWith('Arrow')) return;
                      e.preventDefault();
                      update({
                        ...space,
                        ratio: Math.max(
                          20,
                          Math.min(
                            80,
                            (space.ratio || 50) +
                              (['ArrowLeft', 'ArrowUp'].includes(e.key)
                                ? -5
                                : 5),
                          ),
                        ),
                      });
                    }}
                    style={{
                      [space.vertical ? 'top' : 'left']:
                        (space.ratio || 50) + '%',
                    }}
                  />
                )}
                {[first, second].map(
                  (t, i) =>
                    t && (
                      <SessionPane
                        key={keyFor(t)}
                        session={t}
                        onMenu={(el) => {
                          chooseSecond(!!i);
                          setMenuKey(keyFor(t));
                          popup('actions', el);
                        }}
                        onReady={report}
                        onInserted={() => setPaste(undefined)}
                        focused={!browse && t === active}
                        onFocus={() => chooseSecond(!!i)}
                        insert={paste?.target === keyFor(t) ? paste : undefined}
                      />
                    ),
                )}
              </div>
            ) : (
              <div className="ks-empty">
                <DesktopIcon />
                <h2>{currentSpace}</h2>
                <p>{space.cwd || 'Default directory'}</p>
                {space.selected && (
                  <p>The saved terminal is offline or has ended.</p>
                )}
                <div className="ks-line">
                  {sessions[0] && (
                    <button
                      className="ks-primary"
                      onClick={() => select(sessions[0])}
                    >
                      Resume {shortTitle(sessions[0])}
                    </button>
                  )}
                  <button onClick={() => start()}>New agent</button>
                  <button disabled={busy} onClick={() => run('shell')}>
                    New terminal
                  </button>
                  {sessions.length > 0 && (
                    <button onClick={() => requestClose()}>Close space…</button>
                  )}
                </div>
              </div>
            )}
            {space && panel !== 'terminal' && (
              <Repository
                key={JSON.stringify([
                  space.id,
                  panel,
                  active?.machine,
                  active?.cwd,
                ])}
                space={
                  active
                    ? { ...space, cwd: active.cwd, machine: active.machine }
                    : space
                }
                view={panel}
                close={() => {
                  show('terminal');
                  requestAnimationFrame(() =>
                    document
                      .querySelector<HTMLTextAreaElement>(
                        '.ks-pane.is-focused .xterm textarea',
                      )
                      ?.focus(),
                  );
                }}
              />
            )}
          </div>
          <div className="ks-line ks-footer">
            <i
              className={'ks-dot ' + (error ? 'error' : loaded ? 'live' : '')}
            />
            {currentSpace}{' '}
            {active && panel === 'terminal' && (
              <>
                {' '}
                · {status(active)}
                <button
                  title="Recover after restart when supported, otherwise restart as a shell"
                  onClick={() =>
                    void action(() =>
                      core!.request('keep', {
                        terminal: active.id,
                        keep: !active.keep,
                      }),
                    )
                  }
                >
                  <LoopIcon />
                  {active.keep ? 'Recovery on' : 'Recovery off'}
                </button>
              </>
            )}
            <span />
            {space?.cluster && space.cluster !== cluster
              ? 'Linked cluster inactive'
              : ''}
            {context && (
              <button onClick={() => open('context')}>Review draft</button>
            )}
            <label
              className="ks-cluster"
              title={browse ? returnLabel : cluster || 'Browse clusters'}
            >
              <input
                type="checkbox"
                checked={browse}
                onChange={(e) => setBrowse(e.currentTarget.checked)}
                aria-label={'Browse cluster · ' + clusterName}
              />
              <span>{clusterName}</span>
            </label>
          </div>
        </section>

        <dialog
          ref={sheet}
          onCancel={(e) => {
            if (closingNow) e.preventDefault();
            else open(null);
          }}
          aria-label={
            dialog === 'launch'
              ? 'New tab'
              : dialog === 'actions'
                ? 'Session actions'
                : undefined
          }
          className={
            'ks-dialog ' +
            (dialog === 'launch' || dialog === 'actions' ? 'ks-pop' : '')
          }
          onClick={(e) => {
            if (!closingNow && e.target === sheet.current) {
              const r = e.currentTarget.getBoundingClientRect();
              if (
                e.clientX < r.left ||
                e.clientX > r.right ||
                e.clientY < r.top ||
                e.clientY > r.bottom
              )
                open(null);
            }
          }}
          onKeyDown={(e) => {
            if (
              !['launch', 'actions'].includes(dialog || '') ||
              !['ArrowDown', 'ArrowUp'].includes(e.key) ||
              e.target instanceof HTMLInputElement
            )
              return;
            const items = Array.from(
              e.currentTarget.querySelectorAll<HTMLButtonElement>(
                'button:not(:disabled)',
              ),
            ).filter((x) => x.offsetHeight);
            e.preventDefault();
            items[
              (items.indexOf(document.activeElement as HTMLButtonElement) +
                (e.key === 'ArrowDown' ? 1 : -1) +
                items.length) %
                items.length
            ]?.focus();
          }}
        >
          {dialog === 'actions' && (
            <div
              className="ks-actions"
              onClick={(e) => {
                if ((e.target as Element).closest('button'))
                  open((d) => (d === 'actions' ? null : d));
              }}
            >
              {' '}
              {menuSession && (
                <>
                  <button
                    title={menuSession.pinned ? 'Unpin' : 'Pin agent'}
                    className={menuSession.pinned ? 'on' : ''}
                    onClick={() =>
                      label(
                        menuSession,
                        'herdr.pinned',
                        menuSession.pinned ? '' : '1',
                      )
                    }
                  >
                    <DrawingPinIcon />{' '}
                    {menuSession.pinned ? 'Unpin' : 'Pin session'}
                  </button>
                  <button
                    title="Rename session"
                    onClick={() => {
                      setTarget(menuSession);
                      rename(menuSession.title);
                      open('rename');
                    }}
                  >
                    <Pencil2Icon /> Rename session
                  </button>
                  <button
                    title="Split terminal"
                    onClick={() => {
                      select(menuSession);
                      start(true, anchor.current || undefined);
                    }}
                  >
                    <ColumnsIcon /> Split terminal
                  </button>
                  {second &&
                    (menuSession === first || menuSession === second) && (
                      <>
                        <button
                          title="Rotate split"
                          onClick={() =>
                            update({ ...space, vertical: !space.vertical })
                          }
                        >
                          <RowsIcon /> Rotate split
                        </button>
                        <button
                          title="Remove split"
                          onClick={() => {
                            update({
                              ...space,
                              selected: keyFor(menuSession),
                              second: undefined,
                            });
                            chooseSecond(false);
                          }}
                        >
                          <Cross2Icon /> Remove split
                        </button>
                      </>
                    )}
                  <button
                    title="Park tab · keep running"
                    onClick={() => removeTab(menuSession, true)}
                  >
                    <ArchiveIcon /> Park tab
                  </button>
                  <button
                    title="End program"
                    onClick={() => requestClose(menuSession, true)}
                  >
                    <TrashIcon /> End program
                  </button>
                </>
              )}
              {detail && (
                <button
                  title="Review resource reference for an agent"
                  onClick={resource}
                >
                  <Link2Icon />
                  <span>Share {detail.title}…</span>
                </button>
              )}
            </div>
          )}
          <div className="ks-line ks-heading">
            <span>
              {
                {
                  actions: 'Session actions',
                  launch: split ? 'Split session' : 'New session',
                  create: 'New space',
                  edit: 'Edit space',
                  close: closing?.whole ? 'Close space?' : 'Close tab?',
                  context: 'Review context',
                  rename: 'Rename session',
                  forget: 'Remove space?',
                  peek: 'Session preview',
                }[dialog || 'launch']
              }
            </span>
            <button
              disabled={closingNow}
              onClick={() => open(null)}
              title="Cancel"
            >
              <Cross2Icon />
            </button>
          </div>
          {dialog === 'peek' && target && (
            <>
              <b>{target.title}</b>
              <pre className="ks-preview">{preview}</pre>
              <button
                className="ks-primary"
                disabled={
                  !snapshot.terminals.some((t) => keyFor(t) === keyFor(target))
                }
                onClick={() => select(target)}
              >
                Open session
              </button>
            </>
          )}
          {dialog === 'launch' && space && (
            <LaunchMenu
              key={space.id}
              machine={space.machine}
              cwd={
                (active?.machine === space.machine && active.cwd) || space.cwd
              }
              programs={snapshot.programs}
              busy={busy}
              run={(program, folder) => run(program, split, false, folder)}
              create={() => create()}
            >
              {split &&
                sessions
                  .filter((t) => t !== first)
                  .map((t) => (
                    <button
                      key={t.id}
                      className="ks-entry"
                      onClick={() => select(t, true)}
                    >
                      <Badge t={t} />
                    </button>
                  ))}
              {!space.machine && templates.length > 0 && (
                <>
                  <p>Herdr templates</p>
                  {templates.map((t) => (
                    <button
                      key={t.name}
                      className="ks-entry"
                      disabled={busy}
                      title={t.description}
                      onClick={() => run(t.name, split, true)}
                    >
                      {t.name}
                      <small>{t.description}</small>
                    </button>
                  ))}
                </>
              )}
            </LaunchMenu>
          )}
          {(dialog === 'create' || dialog === 'edit') && (
            <form
              onSubmit={(e) => {
                e.preventDefault();
                if (form.name.trim())
                  selectSpace({ ...form, name: form.name.trim() });
              }}
            >
              <label>
                Name
                <input
                  required
                  maxLength={70}
                  value={form.name}
                  onChange={(e) => setForm({ ...form, name: e.target.value })}
                />
              </label>
              <label>
                Machine
                <select
                  value={form.machine}
                  onChange={(e) =>
                    setForm({ ...form, machine: e.target.value, cwd: '' })
                  }
                >
                  <option value="">This computer</option>
                  {snapshot.machines.map((m) => (
                    <option key={m.name} value={m.name}>
                      {m.name} · {m.state}
                    </option>
                  ))}
                </select>
              </label>
              <label>
                Project folder
                <input
                  placeholder="Default working directory"
                  value={form.cwd}
                  onChange={(e) => setForm({ ...form, cwd: e.target.value })}
                />
              </label>
              {!form.machine && (
                <button
                  type="button"
                  onClick={async () => {
                    const cwd = await desktop?.ai.pickFolder();
                    if (cwd) setForm({ ...form, cwd });
                  }}
                >
                  Browse…
                </button>
              )}
              <label>
                Linked cluster
                <select
                  value={form.cluster || ''}
                  onChange={(e) =>
                    setForm({ ...form, cluster: e.target.value || undefined })
                  }
                >
                  <option value="">Keep current cluster</option>
                  {tabs.map((t) => (
                    <option key={t.id} value={t.id}>
                      {t.name}
                    </option>
                  ))}
                </select>
              </label>
              <p>
                Links switch open Kanivet tabs. Shell credentials and kubeconfig
                stay unchanged. Folder and machine changes apply to new
                sessions.
              </p>
              <div className="ks-line">
                <button className="ks-primary">Save space</button>
                {dialog === 'edit' && !sessions.length && (
                  <button type="button" onClick={() => open('forget')}>
                    Remove space
                  </button>
                )}
              </div>
            </form>
          )}
          {dialog === 'rename' && target && (
            <form
              onSubmit={(e) => {
                e.preventDefault();
                label(target, 'kanivet.title', title.trim());
              }}
            >
              <input
                maxLength={180}
                value={title}
                onChange={(e) => rename(e.target.value)}
              />
              <button className="ks-primary">Save</button>
            </form>
          )}
          {dialog === 'forget' && (
            <>
              <p>
                Forget {form.name} on this computer? Files and Herdr sessions
                stay intact.
              </p>
              <button
                className="ks-danger"
                onClick={() => {
                  save({
                    id: '',
                    spaces: saved.spaces.filter((s) => s.id !== form.id),
                  });
                  open(null);
                }}
              >
                Remove space
              </button>
            </>
          )}
          {dialog === 'close' && closing && (
            <>
              <p>
                {closing.whole ? (
                  <>
                    Closing <strong>{closing.space.name}</strong> will end{' '}
                    {closing.targets.length === 1
                      ? 'its last session'
                      : 'all ' +
                        closing.targets.length +
                        ' sessions, including parked tabs'}{' '}
                    in Kanivet and Herdr.
                  </>
                ) : (
                  'This will end the session in Kanivet and Herdr.'
                )}{' '}
                Unsaved work may be lost.
              </p>
              <div className="ks-close-list">
                {closing.targets.map((t) => (
                  <div className="ks-line" key={keyFor(t)}>
                    <ProgramIcon program={t.program} />
                    <span title={t.title}>{shortTitle(t)}</span>
                    <small>
                      {closing.space.parked?.includes(keyFor(t))
                        ? 'Parked · '
                        : ''}
                      {t.id}
                    </small>
                  </div>
                ))}
              </div>
              <div className="ks-line ks-close-actions">
                <button disabled={busy} onClick={() => open(null)}>
                  Cancel
                </button>
                <button
                  className="ks-danger"
                  disabled={busy || !!error}
                  onClick={() => void closeSessions(closing, true)}
                >
                  {busy
                    ? 'Closing…'
                    : closing.whole
                      ? 'Close space'
                      : 'Close tab'}
                </button>
              </div>
            </>
          )}
          {dialog === 'context' && (
            <>
              <p>
                {active && (
                  <>
                    <strong>
                      {space.name} / {shortTitle(active)} · {active.id}
                    </strong>
                    <br />
                    {shortPath(active.cwd)}
                    <br />
                  </>
                )}
                Check for sensitive information. Only paste into an agent at its
                prompt. The terminal may be running another program.
              </p>
              <label>
                Send to
                <select
                  aria-label="Destination agent"
                  value={
                    active && active.program !== 'shell' ? keyFor(active) : ''
                  }
                  onChange={(e) => {
                    const destination = snapshot.terminals.find(
                      (t) => keyFor(t) === e.target.value,
                    );
                    if (destination) select(destination, false, true);
                  }}
                >
                  <option value="" disabled>
                    Choose an agent
                  </option>
                  {snapshot.terminals
                    .filter((t) => t.program !== 'shell')
                    .map((t) => (
                      <option key={keyFor(t)} value={keyFor(t)}>
                        {spaces.find((x) => x.id === t.space)?.name} /{' '}
                        {shortTitle(t)} · {t.id} · {status(t)}
                      </option>
                    ))}
                </select>
              </label>
              <textarea
                aria-label="Context for agent"
                value={context}
                onChange={(e) => draft(e.target.value)}
              />
              <div className="ks-line">
                <button
                  onClick={() => {
                    draft('');
                    open(null);
                  }}
                >
                  Discard
                </button>
                <button
                  onClick={() => {
                    open(null);
                    focus(false);
                    requestAnimationFrame(() => search.current?.focus());
                  }}
                >
                  Browse sessions
                </button>
                {active &&
                  active.program !== 'shell' &&
                  panel === 'terminal' && (
                    <button
                      className="ks-primary"
                      disabled={
                        ['working', 'blocked'].includes(status(active)) ||
                        !ready.includes(keyFor(active)) ||
                        !context.trim()
                      }
                      onClick={() => {
                        setPaste({
                          target: keyFor(active),
                          text: terminalDraft(context),
                        });
                        draft('');
                        open(null);
                      }}
                    >
                      {['working', 'blocked'].includes(status(active))
                        ? 'Agent busy · '
                        : 'Paste into '}
                      {active.program} · {active.id}
                    </button>
                  )}
              </div>
            </>
          )}
          {issue && <p role="alert">{issue}</p>}
        </dialog>
      </div>
      {!browse && inspectorOpen && (
        <div className="ks-inspector">{inspector}</div>
      )}
    </>
  );
}
