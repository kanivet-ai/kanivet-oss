import { useEffect, useState } from 'react';
import { PlusIcon, CommitIcon } from '@radix-ui/react-icons';
import { core, type Snapshot } from './bridge';
import { ProgramIcon, shortPath } from './ProgramIcon';

const cache = new Map<string, { time: number; installed: string[] }>();
export default function LaunchMenu({
  machine,
  cwd,
  programs,
  run,
  create,
  busy,
  children,
}: {
  machine: string;
  cwd: string;
  programs: Snapshot['programs'];
  run: (program: string, folder?: string) => void;
  create: () => void;
  busy: boolean;
  children: React.ReactNode;
}) {
  const [installed, set] = useState<string[] | null | undefined>(
    cache.get(machine)?.installed,
  );
  const [mode, change] = useState<'new' | 'trees' | 'add'>('new');
  const [trees, list] = useState<string[]>();
  const [error, fail] = useState('');
  const [saving, save] = useState(false);
  const [branch, name] = useState('');
  const [folder, path] = useState<string>();
  useEffect(() => {
    let live = true;
    if (Date.now() - (cache.get(machine)?.time || 0) < 60000) return;
    core?.request<string[]>('installed', { machine }).then(
      (ids) => {
        cache.set(machine, { time: Date.now(), installed: ids });
        if (live) set(ids);
      },
      () => {
        if (live) set(null);
      },
    );
    return () => {
      live = false;
    };
  }, [machine]);
  useEffect(() => {
    if (mode !== 'trees') return;
    let live = true;
    core?.request<string[]>('repo', { machine, cwd, view: 'trees' }).then(
      (items) => {
        if (live) list(items);
      },
      (e) => {
        if (live) fail(e.message);
      },
    );
    return () => {
      live = false;
    };
  }, [mode, cwd, machine]);
  const available = programs.filter((p) => installed?.includes(p.id));
  const missing = programs
    .filter((p) => !installed?.includes(p.id))
    .slice(0, installed === null ? undefined : 2);
  useEffect(() => {
    function key(e: KeyboardEvent) {
      if (mode !== 'new' || e.metaKey || e.ctrlKey || e.altKey || busy) return;
      const agent = available[Number(e.key) - 1];
      if (agent) {
        e.preventDefault();
        run(agent.id);
      }
    }
    window.addEventListener('keydown', key);
    return () => window.removeEventListener('keydown', key);
  });
  const target =
    folder ?? cwd.replace(/\/$/, '') + '-' + branch.split('/').join('-');
  if (mode !== 'new')
    return (
      <div className="ks-trees">
        <button
          onClick={() => {
            fail('');
            change('new');
          }}
          disabled={saving}
        >
          ‹ New tab
        </button>
        <strong>{mode === 'trees' ? 'Open worktree' : 'New worktree'}</strong>
        <small>{shortPath(cwd)}</small>
        {mode === 'trees' ? (
          (trees?.map((tree) => (
            <button key={tree} title={tree} onClick={() => run('shell', tree)}>
              <CommitIcon />
              <span>{shortPath(tree)}</span>
            </button>
          )) ??
          (!error && 'Loading…'))
        ) : (
          <form
            onSubmit={async (e) => {
              e.preventDefault();
              save(true);
              fail('');
              try {
                await core!.request('repo', {
                  machine,
                  cwd,
                  view: 'addTree',
                  branch,
                  path: target,
                });
                run('shell', target);
                change('trees');
              } catch (e) {
                fail(String(e));
              } finally {
                save(false);
              }
            }}
          >
            <label>
              New branch
              <input
                autoFocus
                required
                value={branch}
                onChange={(e) => name(e.target.value)}
              />
            </label>
            <label>
              Folder
              <input
                required
                value={target}
                onChange={(e) => path(e.target.value)}
              />
            </label>
            <button className="ks-primary" disabled={saving || busy}>
              Create and open
            </button>
          </form>
        )}
        {error && <p role="alert">{error}</p>}
      </div>
    );
  return (
    <>
      <button title={cwd} disabled={busy} onClick={() => run('shell')}>
        <ProgramIcon program="shell" />
        <span>Terminal</span>
        <small>
          {navigator.platform.includes('Mac') ? '⌘T' : 'Ctrl Shift T'}
        </small>
      </button>
      <small>Start an agent</small>
      {installed === undefined ? (
        <small>Checking installed agents…</small>
      ) : (
        <>
          {installed === null && (
            <small>Could not check installed agents</small>
          )}
          {[...available, ...missing].map((p, i) => (
            <button
              key={p.id}
              disabled={busy || (installed !== null && i >= available.length)}
              onClick={() => run(p.id)}
            >
              <ProgramIcon program={p.id} />
              <span>{p.name}</span>
              <small>
                {i < available.length
                  ? i < 9
                    ? i + 1
                    : ''
                  : installed !== null
                    ? 'not installed'
                    : ''}
              </small>
            </button>
          ))}
        </>
      )}
      {children}
      <hr />
      <button onClick={create}>
        <PlusIcon />
        New space
      </button>
      <button onClick={() => change('add')}>
        <CommitIcon />
        New worktree…
      </button>
      <button onClick={() => change('trees')}>
        <CommitIcon />
        Open worktree…
      </button>
    </>
  );
}
