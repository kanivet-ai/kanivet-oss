import { useLayoutEffect, useEffect, useRef, useState } from 'react';
import {
  CheckCircledIcon,
  CheckIcon,
  ChevronDownIcon,
  ChevronUpIcon,
  ColumnsIcon,
  RowsIcon,
  MagnifyingGlassIcon,
  FileIcon,
  ListBulletIcon,
} from '@radix-ui/react-icons';
import type { editor } from 'monaco-editor';
import { DiffEditor } from '../MonacoEditor';
import {
  installKanivetMonacoTheme,
  KANIVET_MONACO_THEME,
} from '../../utils/monacoTheme';
import { fileLanguage, fileDrag } from './repositoryFile';
import { core } from './bridge';

export interface ReviewSource {
  cwd: string;
  machine: string;
  view: string;
  repo?: string;
  login?: string;
  profile?: string;
  number?: number;
  commit?: string;
}
const groups = {
  conflict: 'Conflicts · ours vs working tree',
  staged: 'Staged',
  working: 'Unstaged',
  untracked: 'Untracked',
  commit: 'Changed files',
  pull: 'Changed files',
};
interface Change {
  file: string;
  previous?: string;
  status: string;
  group: keyof typeof groups;
  additions?: number;
  deletions?: number;
}
export interface Comparison {
  branch?: string;
  root?: string;
  files: Change[];
  base?: string;
  head?: string;
  total?: number;
}
interface Diff {
  original?: string;
  modified?: string;
  notice?: string;
  additions?: number;
  deletions?: number;
}
const key = (f: Change) => f.group + ':' + f.file;

function FileDiff({
  source,
  result,
  file,
  split,
  layout,
}: {
  split?: boolean;
  layout: (value: boolean) => void;
  source: ReviewSource;
  result: Comparison;
  file: Change;
}) {
  const [diff, set] = useState<Diff>();

  const editor = useRef<editor.IStandaloneDiffEditor>();
  // The React wrapper otherwise disposes models while the diff widget is
  // still listening to them, which throws on rapid file switches.
  useLayoutEffect(
    () => () => {
      const instance = editor.current;
      const models = instance?.getModel();
      instance?.setModel(null);
      models?.original.dispose();
      models?.modified.dispose();
      editor.current = undefined;
    },
    [],
  );
  const container = useRef<HTMLDivElement>(null);
  const [wide, measure] = useState(false);
  useEffect(() => {
    const observer = new ResizeObserver(([entry]) =>
      measure(entry.contentRect.width >= 710),
    );
    observer.observe(container.current!);
    return () => observer.disconnect();
  }, []);
  useEffect(() => {
    let current = true;
    core!
      .request<Diff>(source.repo ? 'github' : 'review', {
        ...source,
        view: 'diff',
        ...file,
        base: result.base,
        head: result.head,
      })
      .then(
        (r) => {
          if (current) set(r);
        },
        (e) => {
          if (current)
            set({
              notice: String(e)
                .split(/Error: /)
                .pop(),
            });
        },
      );
    return () => {
      current = false;
    };
  }, [source, result, file]);
  const side = split ?? wide;
  const added = diff?.additions ?? file.additions;
  const removed = diff?.deletions ?? file.deletions;
  const available = diff && !diff.notice && diff.original !== diff.modified;
  return (
    <div ref={container} className="kr-diff">
      <div className="ks-line kr-tools">
        <span title={file.file}>
          {file.previous ? file.previous + ' → ' : ''}
          {file.file}
        </span>
        {added !== undefined && <small className="kr-plus">+{added}</small>}
        {removed !== undefined && (
          <small className="kr-minus">−{removed}</small>
        )}
        {available && (
          <>
            <button
              title="Previous change"
              onClick={() => editor.current?.goToDiff('previous')}
            >
              <ChevronUpIcon />
            </button>
            <button
              title="Next change"
              onClick={() => editor.current?.goToDiff('next')}
            >
              <ChevronDownIcon />
            </button>
            <div
              className="ap-segmented ap-segmented--sm"
              role="group"
              aria-label="Diff layout"
            >
              <button
                title="Unified"
                aria-pressed={!side}
                onClick={() => layout(false)}
              >
                <RowsIcon />
              </button>
              <button
                title="Side by side"
                aria-pressed={side}
                onClick={() => layout(true)}
              >
                <ColumnsIcon />
              </button>
            </div>
          </>
        )}
      </div>
      <div className="kr-code">
        {available ? (
          <DiffEditor
            original={diff.original}
            modified={diff.modified}
            language={fileLanguage(file.file)}
            theme={KANIVET_MONACO_THEME}
            beforeMount={installKanivetMonacoTheme}
            onMount={(instance) => {
              editor.current = instance;
            }}
            options={{
              readOnly: true,
              originalEditable: false,
              automaticLayout: true,
              renderSideBySide: side,
              useInlineViewWhenSpaceIsLimited: false,
              ignoreTrimWhitespace: false,
              renderOverviewRuler: false,
              scrollBeyondLastLine: false,
              links: false,
              minimap: { enabled: false },
              fontSize: 12,
              lineNumbersMinChars: 3,
              hideUnchangedRegions: { enabled: true, contextLineCount: 4 },
              fontFamily: "'Kanivet Mono', Menlo, monospace",
            }}
          />
        ) : (
          <div className="kr-empty">
            {!diff ? 'Loading diff…' : diff.notice || 'No text changes'}
          </div>
        )}
      </div>
    </div>
  );
}

export default function ReviewFiles({
  source,
  result,
}: {
  source: ReviewSource;
  result: Comparison;
}) {
  const [split, layout] = useState<boolean>();
  const [query, filter] = useState('');
  const [selection, select] = useState('');
  const [viewed, mark] = useState(new Set<string>());
  const [hidden, hide] = useState(false);
  const files = result.files.filter((row) =>
    row.file.toLowerCase().includes(query.toLowerCase()),
  );
  const ordered = Object.keys(groups).flatMap((group) =>
    files.filter((f) => f.group === group),
  );
  const file = ordered.find((f) => key(f) === selection) ?? ordered[0];
  const index = ordered.indexOf(file);
  const list = useRef<HTMLDivElement>(null);
  const active = file && key(file);
  useEffect(() => {
    list.current
      ?.querySelector('[aria-current=true]')
      ?.scrollIntoView({ block: 'nearest' });
  }, [active, hidden]);
  function next(step: number) {
    select(key(ordered[(index + step + ordered.length) % ordered.length]));
  }
  const [branch, upstream] = result.branch?.split('...') || [];
  return (
    <>
      <div className="ks-line kr-summary">
        <span title={result.branch || result.root}>
          {branch || 'Review'}
          {upstream && <small> → {upstream}</small>}
        </span>
        {!!result.files.length && (
          <>
            <progress value={viewed.size} max={result.files.length} />
            <small>
              {viewed.size} / {result.files.length} viewed
            </small>
          </>
        )}
      </div>
      {result.total && result.total > result.files.length ? (
        <small>
          Showing the first {result.files.length} of {result.total} files
        </small>
      ) : null}
      {!result.files.length ? (
        <div className="kr-empty">
          <CheckCircledIcon width="24" height="24" />
          {source.view === 'working'
            ? 'Working tree clean'
            : 'No changed files'}
        </div>
      ) : (
        <div className="kr-review">
          {!hidden && (
            <div className="kr-list">
              <div className="ks-line ks-search">
                <MagnifyingGlassIcon />
                <input
                  placeholder="Filter files"
                  aria-label="Filter changed files"
                  value={query}
                  onChange={(e) => filter(e.target.value)}
                />
                <small>{files.length}</small>
              </div>
              <div
                className="kr-scroll"
                ref={list}
                onKeyDown={(e) => {
                  if (!['ArrowDown', 'ArrowUp'].includes(e.key) || !file)
                    return;
                  e.preventDefault();
                  next(e.key === 'ArrowDown' ? 1 : -1);
                  requestAnimationFrame(() =>
                    list.current
                      ?.querySelector<HTMLButtonElement>('[aria-current=true]')
                      ?.focus(),
                  );
                }}
              >
                {ordered.map((row, i) => {
                  const pos = row.file.lastIndexOf('/');
                  return (
                    <div key={key(row)}>
                      {ordered[i - 1]?.group !== row.group && (
                        <div className="kr-group">
                          {groups[row.group]}{' '}
                          <small>
                            {files.filter((f) => f.group === row.group).length}
                          </small>
                        </div>
                      )}
                      <button
                        title={row.file}
                        {...fileDrag(
                          !source.machine && row.status !== 'D'
                            ? result.root
                            : undefined,
                          row.file,
                        )}
                        aria-current={row === file}
                        className="kr-file"
                        onClick={() => select(key(row))}
                      >
                        {viewed.has(key(row)) ? (
                          <CheckIcon className="kr-plus" />
                        ) : (
                          <FileIcon />
                        )}
                        <span>{row.file.slice(pos + 1)}</span>
                        <small>{row.file.slice(0, Math.max(pos, 0))}</small>
                        <b data-status={row.status}>{row.status}</b>
                      </button>
                    </div>
                  );
                })}
                {!file && <div className="kr-empty">No matching files</div>}
              </div>
            </div>
          )}
          {file && (
            <div className="kr-preview">
              <div className="ks-line kr-nav">
                <button
                  title={hidden ? 'Show files' : 'Hide files'}
                  onClick={() => hide(!hidden)}
                >
                  <ListBulletIcon />
                </button>
                <button
                  title="Previous file"
                  disabled={ordered.length < 2}
                  onClick={() => next(-1)}
                >
                  <ChevronUpIcon />
                </button>
                <small>
                  {index + 1} of {ordered.length}
                </small>
                <button
                  title="Next file"
                  disabled={ordered.length < 2}
                  onClick={() => next(1)}
                >
                  <ChevronDownIcon />
                </button>
                <span />
                <label>
                  <input
                    type="checkbox"
                    checked={viewed.has(active)}
                    onChange={(e) => {
                      const updated = new Set(viewed);
                      if (e.target.checked) updated.add(active);
                      else updated.delete(active);
                      mark(updated);
                    }}
                  />
                  Viewed
                </label>
              </div>
              <FileDiff
                key={active}
                split={split}
                layout={layout}
                source={source}
                result={result}
                file={file}
              />
            </div>
          )}
        </div>
      )}
    </>
  );
}
