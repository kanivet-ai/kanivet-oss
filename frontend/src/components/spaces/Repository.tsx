import { useEffect, useRef, useState, useMemo } from 'react';
import {
  ArrowLeftIcon,
  Cross2Icon,
  EnterFullScreenIcon,
  ExitFullScreenIcon,
  ReloadIcon,
  FileIcon,
  CommitIcon,
  GitHubLogoIcon,
  CounterClockwiseClockIcon,
  MagnifyingGlassIcon,
  ExternalLinkIcon,
} from '@radix-ui/react-icons';
import { core, type Space } from './bridge';
import ReviewFiles, { type Comparison, type ReviewSource } from './ReviewFiles';
import FileBrowser from './FileBrowser';
import './Repository.css';

type Mode = 'files' | 'working' | 'history' | 'pulls';
type Revision = {
  id: string | number;
  title: string;
  author: string;
  date: string;
  draft?: boolean;
  head?: string;
  base?: string;
};
type Account = { profile: string; login: string; repo: string };
type Accounts = {
  system?: string;
  kanivet?: string;
  pending?: boolean;
  code?: string;
};
const openExternal = (url: string) =>
  window.open(url, '_blank', 'noopener,noreferrer');
const message = (error: unknown) =>
  String(error)
    .split(/Error: /)
    .pop();

function SignIn({
  space,
  connect,
}: {
  space: Space;
  connect: (a: Account) => void;
}) {
  const [accounts, set] = useState<Accounts>();
  const [repo, setRepo] = useState('');
  const [error, fail] = useState<string>();
  const [tick, refresh] = useState(0);
  useEffect(() => {
    let current = true;
    let timer: number;
    async function check() {
      try {
        const repo = await core!.request<string>('review', {
          view: 'origin',
          cwd: space.cwd,
          machine: space.machine,
        });
        if (!current) return;
        setRepo(repo);
        const result = await core!.request<Accounts>('github', {
          view: 'accounts',
        });
        if (!current) return;
        if (result.pending) timer = window.setTimeout(check, 1800);
        set(result);
      } catch (e) {
        if (current) fail(message(e));
      }
    }
    check();
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [space.cwd, space.machine, tick]);
  async function auth(view: 'login' | 'cancel') {
    fail(undefined);
    set(undefined);
    try {
      await core!.request('github', { view });
      refresh((n) => n + 1);
    } catch (e) {
      fail(message(e));
    }
  }
  return (
    <div className="kr-empty">
      <GitHubLogoIcon width="26" height="26" />
      <strong>{repo || 'Pull requests'}</strong>
      {error ? (
        <>
          <span role="alert">{error}</span>
          <button
            onClick={() => {
              fail(undefined);
              refresh((n) => n + 1);
            }}
          >
            Retry
          </button>
          <button onClick={() => openExternal('https://cli.github.com/')}>
            Get GitHub CLI <ExternalLinkIcon />
          </button>
        </>
      ) : !accounts ? (
        'Checking GitHub CLI…'
      ) : accounts.pending ? (
        <>
          <span>Enter this code on GitHub</span>
          <code>{accounts.code}</code>
          <button
            className="ks-primary"
            onClick={() => openExternal('https://github.com/login/device')}
          >
            Open GitHub <ExternalLinkIcon />
          </button>
          <button onClick={() => auth('cancel')}>Cancel</button>
        </>
      ) : (
        <>
          <span>Choose an account to read open pull requests.</span>
          {(['kanivet', 'system'] as const).map((profile) => {
            const login = accounts[profile];
            return (
              login && (
                <button
                  key={profile}
                  onClick={() => connect({ profile, repo, login })}
                >
                  Use @{login}{' '}
                  <small>
                    {profile === 'system' ? 'GitHub CLI' : 'Kanivet'}
                  </small>
                </button>
              )
            );
          })}
          <button className="ks-primary" onClick={() => auth('login')}>
            Sign in with GitHub <ExternalLinkIcon />
          </button>
          <small>Browser sign-in uses GitHub CLI on this computer.</small>
        </>
      )}
    </div>
  );
}

function Revisions({
  source,
  choose,
}: {
  source: ReviewSource;
  choose: (r: Revision) => void;
}) {
  const [rows, set] = useState<Revision[]>();
  const [error, fail] = useState<string>();
  const [query, filter] = useState('');
  useEffect(() => {
    let current = true;
    core!.request<Revision[]>(source.repo ? 'github' : 'review', source).then(
      (data) => {
        if (current) set(data);
      },
      (e) => {
        if (current) fail(message(e));
      },
    );
    return () => {
      current = false;
    };
  }, [source]);
  if (error || !rows?.length)
    return (
      <div className="kr-empty">
        {error ||
          (!rows
            ? 'Loading…'
            : source.repo
              ? 'No open pull requests'
              : 'No commits')}
      </div>
    );
  const matches = rows.filter((r) =>
    (r.id + ' ' + r.author + ' ' + r.title + ' ' + (r.head || ''))
      .toLowerCase()
      .includes(query.toLowerCase()),
  );
  return (
    <div className="kr-revisions">
      <div className="ks-line ks-search">
        <MagnifyingGlassIcon />
        <input
          aria-label="Filter revisions"
          placeholder={
            source.repo
              ? 'Filter recent pull requests'
              : 'Filter recent commits'
          }
          value={query}
          onChange={(e) => filter(e.target.value)}
        />
        <small>{matches.length}</small>
      </div>
      {matches.map((r) => (
        <button key={r.id} onClick={() => choose(r)} title={r.title}>
          <CommitIcon />
          <div>
            <b>
              {r.draft ? 'Draft · ' : ''}
              {r.title}
            </b>
            <small>
              {source.repo
                ? '#' + r.id + ' · ' + r.head + ' → ' + r.base
                : String(r.id).slice(0, 8)}{' '}
              · {r.author}
            </small>
          </div>
          <small>{r.date}</small>
        </button>
      ))}
      {!matches.length && <div className="kr-empty">No matches</div>}
      {rows.length === 50 && <small>Showing the latest 50 results</small>}
    </div>
  );
}

function ComparisonView({ source }: { source: ReviewSource }) {
  const [result, set] = useState<Comparison>();
  const [error, fail] = useState<string>();
  useEffect(() => {
    let current = true;
    core!.request<Comparison>(source.repo ? 'github' : 'review', source).then(
      (r) => {
        if (current) set(r);
      },
      (e) => {
        if (current) fail(message(e));
      },
    );
    return () => {
      current = false;
    };
  }, [source]);
  if (error || !result)
    return <div className="kr-empty">{error || 'Loading changes…'}</div>;
  return <ReviewFiles result={result} source={source} />;
}

export default function Repository({
  space,
  view,
  close,
}: {
  space: Space;
  view: 'files' | 'changes';
  close: () => void;
}) {
  const [mode, switchMode] = useState<Mode>(
    view === 'files' ? 'files' : 'working',
  );
  const [account, connect] = useState<Account>();
  const [revision, choose] = useState<Revision>();
  const [generation, refresh] = useState(0);
  const [width, resize] = useState(0);
  const [expanded, expand] = useState(false);
  const panel = useRef<HTMLElement>(null);
  const { cwd = '', machine } = space;
  // Stable across terminal activity, resizing, and full-screen toggles.
  const source = useMemo<ReviewSource>(
    () => ({
      cwd,
      machine,
      ...(mode === 'pulls' ? account : {}),
      view: revision ? (mode === 'pulls' ? 'pull' : 'commit') : mode,
      ...(revision
        ? mode === 'pulls'
          ? { number: Number(revision.id) }
          : { commit: String(revision.id) }
        : {}),
    }),
    [cwd, machine, mode, revision, account],
  );
  function setWidth(w: number) {
    const max = panel.current?.parentElement?.clientWidth || 0;
    resize(Math.max(340, Math.min(max, w)));
  }
  return (
    <aside
      ref={panel}
      className={'ks-side kr' + (expanded ? ' kr-wide' : '')}
      style={width && !expanded ? { width } : undefined}
      aria-label="Repository"
    >
      {!expanded && (
        <div
          role="separator"
          aria-label={view === 'files' ? 'Files width' : 'Review width'}
          aria-orientation="vertical"
          tabIndex={0}
          className="ks-divider kr-resize"
          onPointerDown={(e) => e.currentTarget.setPointerCapture(e.pointerId)}
          onPointerMove={(e) => {
            if (e.currentTarget.hasPointerCapture(e.pointerId))
              setWidth(
                panel.current!.getBoundingClientRect().right - e.clientX,
              );
          }}
          onDoubleClick={() => resize(0)}
          onKeyDown={(e) => {
            if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
              e.preventDefault();
              setWidth(
                panel.current!.clientWidth + (e.key === 'ArrowLeft' ? 48 : -48),
              );
            }
          }}
        />
      )}
      <div className="ks-line kr-head">
        {view === 'files' ? <FileIcon /> : <CommitIcon />}
        <span title={cwd}>
          {cwd.split(/[\\/]/).filter(Boolean).pop() || space.name}
        </span>
        <button title="Refresh" onClick={() => refresh((n) => n + 1)}>
          <ReloadIcon />
        </button>
        <button
          title={
            expanded
              ? 'Restore panel'
              : view === 'files'
                ? 'Expand files'
                : 'Expand review'
          }
          onClick={() => expand(!expanded)}
        >
          {expanded ? <ExitFullScreenIcon /> : <EnterFullScreenIcon />}
        </button>
        <button title="Close panel" onClick={close}>
          <Cross2Icon />
        </button>
      </div>
      {view === 'changes' && (
        <div
          className="ap-segmented ap-segmented--sm kr-modes"
          role="group"
          aria-label="Review source"
        >
          {(['working', 'history', 'pulls'] as const).map((m) => (
            <button
              key={m}
              aria-pressed={mode === m}
              onClick={() => {
                switchMode(m);
                choose(undefined);
              }}
            >
              {m === 'working' ? (
                <>
                  <CommitIcon />
                  Changes
                </>
              ) : m === 'history' ? (
                <>
                  <CounterClockwiseClockIcon />
                  History
                </>
              ) : (
                <>
                  <GitHubLogoIcon />
                  GitHub
                </>
              )}
            </button>
          ))}
        </div>
      )}
      {mode === 'pulls' && account && (
        <div className="ks-line kr-caption">
          <span>{account.repo}</span>
          <button
            title="Choose GitHub account"
            onClick={() => {
              connect(undefined);
              choose(undefined);
            }}
          >
            @{account.login}
          </button>
        </div>
      )}
      {revision && (
        <div className="ks-line kr-caption">
          <button title="Back to list" onClick={() => choose(undefined)}>
            <ArrowLeftIcon />
          </button>
          <span title={revision.title}>{revision.title}</span>
          {account && mode === 'pulls' && (
            <button
              title="Open pull request on GitHub"
              onClick={() =>
                openExternal(
                  'https://github.com/' + account.repo + '/pull/' + revision.id,
                )
              }
            >
              #{revision.id}
              <ExternalLinkIcon />
            </button>
          )}
        </div>
      )}
      <div
        className="kr-body"
        key={mode === 'files' ? 'files' : JSON.stringify([generation, source])}
      >
        {mode === 'files' ? (
          <FileBrowser source={source} generation={generation} />
        ) : mode === 'pulls' && !account ? (
          <SignIn space={space} connect={connect} />
        ) : revision || mode === 'working' ? (
          <ComparisonView source={source} />
        ) : (
          <Revisions source={source} choose={choose} />
        )}
      </div>
    </aside>
  );
}
