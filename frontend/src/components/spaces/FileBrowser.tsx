import { useEffect, useMemo, useRef, useState } from 'react';
import { useVirtualizer } from '@tanstack/react-virtual';
import {
  ChevronDownIcon,
  ChevronRightIcon,
  CodeIcon,
  Cross2Icon,
  FileIcon,
  FileTextIcon,
  ImageIcon,
  MagnifyingGlassIcon,
} from '@radix-ui/react-icons';
import { core } from './bridge';
import { fileDrag, fileLanguage } from './repositoryFile';
import type { ReviewSource } from './ReviewFiles';
import FilePreview from './FilePreview';
import './FileBrowser.css';

interface Listing {
  root: string;
  files: string[];
  changes: Record<string, string>;
}
interface Entry {
  path: string;
  name: string;
  depth: number;
  folder: boolean;
}
const order = new Intl.Collator(undefined, {
  numeric: true,
  sensitivity: 'base',
});
const parent = (path: string) =>
  path.slice(0, Math.max(0, path.lastIndexOf('/')));

function indexFiles(files: string[]) {
  const folders = new Map<string, Entry[]>([['', []]]);
  const leaves: Entry[] = [];
  for (const file of files) {
    let path = '';
    const parts = file.split('/');
    parts.forEach((name, depth) => {
      const dir = path;
      path = dir ? dir + '/' + name : name;
      const folder = depth < parts.length - 1;
      if (folder && folders.has(path)) return;
      const entry = { path, name, depth, folder };
      folders.get(dir)!.push(entry);
      if (folder) folders.set(path, []);
      else leaves.push(entry);
    });
  }
  for (const entries of folders.values())
    entries.sort(
      (a, b) =>
        Number(b.folder) - Number(a.folder) || order.compare(a.name, b.name),
    );
  return { folders, leaves };
}

function Icon({ entry, open }: { entry: Entry; open: boolean }) {
  if (entry.folder)
    return (
      <>
        {open ? <ChevronDownIcon /> : <ChevronRightIcon />}
        <svg
          width="16"
          height="16"
          viewBox="0 0 16 16"
          aria-hidden="true"
          className="kf-folder"
        >
          <path
            d="M1.5 4Q1.5 2.5 3 2.5H6L7.7 4.3H13Q14.5 4.3 14.5 5.8V12Q14.5 13.5 13 13.5H3Q1.5 13.5 1.5 12Z"
            stroke="currentColor"
            fill="currentColor"
            fillOpacity={open ? 0.35 : 0.14}
          />
        </svg>
      </>
    );
  if (/\.(png|jpe?g|gif|webp|svg)$/i.test(entry.name))
    return <ImageIcon className="kf-media" />;
  const lang = fileLanguage(entry.name);
  if (lang === 'markdown') return <FileTextIcon className="kf-doc" />;
  if (lang === 'plaintext') return <FileIcon />;
  return <CodeIcon className={'kf-lang kf-' + lang} />;
}

function FileList({
  data,
  local,
  file,
  select,
}: {
  data: Listing;
  local: boolean;
  file: string;
  select: (path: string) => void;
}) {
  const [query, filter] = useState('');
  const [expanded, setExpanded] = useState(new Set<string>());
  const [cursor, move] = useState('');
  const list = useRef<HTMLDivElement>(null);
  const search = useRef<HTMLInputElement>(null);
  const index = useMemo(() => indexFiles(data.files), [data.files]);
  const term = query.trim().toLowerCase();
  const rows = useMemo(() => {
    if (term) {
      const names: Entry[] = [],
        paths: Entry[] = [];
      for (const row of index.leaves) {
        if (row.name.toLowerCase().includes(term)) names.push(row);
        else if (row.path.toLowerCase().includes(term)) paths.push(row);
      }
      return names.concat(paths);
    }
    const result: Entry[] = [];
    const visit = (dir: string) => {
      for (const row of index.folders.get(dir) || []) {
        result.push(row);
        if (row.folder && expanded.has(row.path)) visit(row.path);
      }
    };
    visit('');
    return result;
  }, [term, index, expanded]);
  const virtual = useVirtualizer({
    count: rows.length,
    getScrollElement: () => list.current,
    estimateSize: () => 28,
    overscan: 10,
  });
  const current = useMemo(
    () =>
      cursor
        ? Math.max(
            0,
            rows.findIndex((r) => r.path === cursor),
          )
        : 0,
    [rows, cursor],
  );
  function activate(row: Entry) {
    move(row.path);
    if (!row.folder) {
      select(row.path);
      return;
    }
    const next = new Set(expanded);
    if (!next.delete(row.path)) next.add(row.path);
    setExpanded(next);
  }
  function change(text: string) {
    filter(text);
    move('');
    if (list.current) list.current.scrollTop = 0;
  }
  function key(e: React.KeyboardEvent) {
    if (e.target !== list.current && e.target !== search.current) return;
    const row = rows[current];
    if (e.key === 'Escape' && query) {
      e.stopPropagation();
      change('');
      search.current?.focus();
      return;
    }
    if (!row) return;
    let i = current;
    if (e.key === 'ArrowDown') i++;
    else if (e.key === 'ArrowUp') i--;
    else if (e.key === 'Enter') {
      activate(row);
    } else if (e.target !== search.current && !term && e.key === 'ArrowRight') {
      if (row.folder && !expanded.has(row.path)) activate(row);
      else if (row.folder) i++;
    } else if (e.target !== search.current && !term && e.key === 'ArrowLeft') {
      if (row.folder && expanded.has(row.path)) activate(row);
      else i = rows.findIndex((r) => r.path === parent(row.path));
    } else return;
    e.preventDefault();
    e.stopPropagation();
    if (rows[i]) {
      move(rows[i].path);
      virtual.scrollToIndex(i, { align: 'auto' });
    }
  }
  return (
    <section className="kf-tree" onKeyDown={key} aria-label="Project files">
      <div className="ks-line ks-search">
        <MagnifyingGlassIcon />
        <input
          ref={search}
          aria-label="Search files"
          placeholder="Search files"
          value={query}
          onChange={(e) => change(e.target.value)}
        />
        {query ? (
          <button
            title="Clear search"
            onClick={() => {
              change('');
              search.current?.focus();
            }}
          >
            <Cross2Icon />
          </button>
        ) : (
          <small>{data.files.length.toLocaleString()}</small>
        )}
      </div>
      <div
        ref={list}
        className="kf-scroll"
        role="tree"
        aria-label="Files"
        tabIndex={0}
        aria-activedescendant={rows.length ? 'kf-row-' + current : undefined}
      >
        <div style={{ height: virtual.getTotalSize(), position: 'relative' }}>
          {virtual.getVirtualItems().map(({ index: i, start }) => {
            const row = rows[i];
            const open = expanded.has(row.path);
            const status = Object.prototype.hasOwnProperty.call(
              data.changes,
              row.path,
            )
              ? data.changes[row.path]
              : '';
            return (
              <button
                id={'kf-row-' + i}
                key={row.path}
                tabIndex={-1}
                role="treeitem"
                aria-level={term ? 1 : row.depth + 1}
                aria-expanded={row.folder ? open : undefined}
                aria-selected={file === row.path}
                className={'kf-row' + (current === i ? ' kf-cursor' : '')}
                style={{
                  transform: 'translateY(' + start + 'px)',
                  paddingLeft: term
                    ? 8
                    : 6 + Math.min(row.depth, 10) * 14 + (row.folder ? 0 : 19),
                }}
                title={row.path}
                {...fileDrag(
                  local && !row.folder ? data.root : undefined,
                  row.path,
                )}
                onClick={() => {
                  list.current?.focus({ preventScroll: true });
                  activate(row);
                }}
              >
                <Icon entry={row} open={open} />
                <span>{row.name}</span>
                {term && row.depth > 0 && <small>{parent(row.path)}</small>}
                {status && <b data-status={status}>{status}</b>}
              </button>
            );
          })}
        </div>
        {!rows.length && (
          <div className="kr-empty">
            {term ? 'No matching files' : 'No project files'}
          </div>
        )}
      </div>
    </section>
  );
}

export default function FileBrowser({
  source,
  generation,
}: {
  source: ReviewSource;
  generation: number;
}) {
  const [data, set] = useState<Listing>();
  const [error, fail] = useState('');
  const [file, select] = useState('');
  const [wrap, setWrap] = useState<boolean>();
  useEffect(() => {
    let current = true;
    fail('');
    core!.request<Listing>('review', source).then(
      (list) => {
        if (!current) return;
        set(list);
        select((path) => (list.files.includes(path) ? path : ''));
      },
      (err) => {
        if (current) fail(String(err).split('Error: ').pop()!);
      },
    );
    return () => {
      current = false;
    };
  }, [source, generation]);
  if (error || !data)
    return <div className="kr-empty">{error || 'Loading files…'}</div>;
  return (
    <div className={'kf' + (file ? ' kf-open' : '')}>
      <FileList
        data={data}
        local={!source.machine}
        file={file}
        select={select}
      />
      {file ? (
        <section className="kf-preview">
          <FilePreview
            back={() => select('')}
            wrapOverride={wrap}
            setWrap={setWrap}
            key={file}
            file={file}
            source={source}
            generation={generation}
          />
        </section>
      ) : (
        <div className="kr-empty kf-placeholder">
          <FileTextIcon width={28} height={28} />
          Select a file to preview
        </div>
      )}
    </div>
  );
}
