import { useEffect, useState } from 'react';
import { core, type Space } from './bridge';
import { ReloadIcon, ArrowLeftIcon } from '@radix-ui/react-icons';
export default function Repository({
  space,
  view,
}: {
  space: Space;
  view: 'files' | 'changes';
}) {
  const [file, select] = useState('');
  const [query, filter] = useState('');
  const [data, set] = useState<string | string[]>('');
  const [error, fail] = useState('');
  const [rev, refresh] = useState(0);
  const { machine, cwd } = space;
  useEffect(() => {
    let current = true;
    set('Loading…');
    fail('');
    core
      ?.request<
        string | string[]
      >('repo', { machine, cwd, view: file ? 'show' : view, file })
      .then(
        (r) => {
          if (current) set(r);
        },
        (e) => {
          if (current) fail(e.message);
        },
      );
    return () => {
      current = false;
    };
  }, [machine, cwd, file, view, rev]);
  const files = Array.isArray(data)
    ? data.filter((path) => path.toLowerCase().includes(query.toLowerCase()))
    : null;
  return (
    <section className="ks-repo">
      <div className="ks-line ks-heading">
        {file && (
          <button onClick={() => select('')}>
            <ArrowLeftIcon />
            Files
          </button>
        )}
        <span>
          {view === 'changes' ? 'Working tree' : file || 'Tracked files · HEAD'}{' '}
          · {cwd}
        </span>
        <button title="Refresh" onClick={() => refresh((r) => r + 1)}>
          <ReloadIcon />
        </button>
      </div>
      {error ? (
        <p role="alert">{error}</p>
      ) : files ? (
        <>
          <input
            placeholder="Filter tracked files"
            value={query}
            onChange={(e) => filter(e.target.value)}
          />
          {files.slice(0, 500).map((f) => (
            <button key={f} onClick={() => select(f)}>
              {f}
            </button>
          ))}
          {files.length > 500 && (
            <p>Showing 500 matches. Refine the filter to see more.</p>
          )}
        </>
      ) : (
        <pre>
          {(data as string).split('\n').map((line, i) => (
            <div
              key={i}
              className={
                view !== 'changes'
                  ? ''
                  : line.startsWith('+')
                    ? 'ks-add'
                    : line.startsWith('-')
                      ? 'ks-del'
                      : ''
              }
            >
              {line || ' '}
            </div>
          ))}
        </pre>
      )}
    </section>
  );
}
