import { useState, useEffect, useRef } from 'react';
import {
  ArrowLeftIcon,
  CheckIcon,
  CodeIcon,
  CopyIcon,
  EyeOpenIcon,
  MagnifyingGlassIcon,
} from '@radix-ui/react-icons';
import type { editor } from 'monaco-editor';
import { Editor } from '../MonacoEditor';
import { MarkdownBody } from './MarkdownBody';
import {
  installKanivetMonacoTheme,
  KANIVET_MONACO_THEME,
} from '../../utils/monacoTheme';
import { core } from './bridge';
import type { ReviewSource } from './ReviewFiles';
import { fileLanguage } from './repositoryFile';

const languageLabels: Record<string, string> = {
  plaintext: 'Plain text',
  typescript: 'TypeScript',
  javascript: 'JavaScript',
  yaml: 'YAML',
  json: 'JSON',
  css: 'CSS',
  html: 'HTML',
  sql: 'SQL',
  xml: 'XML',
  ini: 'INI',
};

interface Preview {
  text?: string;
  image?: string;
  notice?: string;
  size?: number;
}

export default function FilePreview({
  file,
  source,
  generation,
  wrapOverride,
  setWrap,
  back,
}: {
  file: string;
  source: ReviewSource;
  generation: number;
  wrapOverride?: boolean;
  setWrap: (value: boolean) => void;
  back: () => void;
}) {
  const [content, set] = useState<Preview>();
  const [copy, setCopy] = useState('');
  const language = fileLanguage(file);
  const wrap =
    wrapOverride ?? (language === 'markdown' || language === 'plaintext');
  const [raw, showRaw] = useState(false);
  const instance = useRef<editor.IStandaloneCodeEditor>();
  const pos = file.lastIndexOf('/') + 1;
  useEffect(() => {
    let current = true;
    core!.request<Preview>('review', { ...source, view: 'file', file }).then(
      (value) => {
        if (current) set(value);
      },
      (err) => {
        if (current) set({ notice: String(err).split('Error: ').pop() });
      },
    );
    return () => {
      current = false;
    };
  }, [source, file, generation]);
  useEffect(() => {
    if (!copy) return;
    const id = setTimeout(() => setCopy(''), 1600);
    return () => clearTimeout(id);
  }, [copy]);
  const text = content?.text;
  const markdown =
    language === 'markdown' && text !== undefined && text.length < 200000;
  const reading = markdown && !raw;
  const size = content?.size;
  return (
    <>
      <div className="ks-line kr-caption kf-path">
        <button title="Back to files" className="kf-back" onClick={back}>
          <ArrowLeftIcon />
        </button>
        <span title={file}>
          <small>{file.slice(0, pos)}</small>
          <strong>{file.slice(pos)}</strong>
        </span>
        <button
          title={copy || 'Copy relative path'}
          onClick={() =>
            navigator.clipboard.writeText(file).then(
              () => setCopy('Copied'),
              () => setCopy('Copy failed'),
            )
          }
        >
          {copy === 'Copied' ? <CheckIcon /> : <CopyIcon />}
        </button>
        {markdown && (
          <button
            title={reading ? 'Show Markdown source' : 'Preview Markdown'}
            onClick={() => showRaw(!raw)}
          >
            {reading ? <CodeIcon /> : <EyeOpenIcon />}
          </button>
        )}
        {text !== undefined && !reading && (
          <>
            <button
              title="Find in file"
              onClick={() => instance.current?.getAction('actions.find')?.run()}
            >
              <MagnifyingGlassIcon />
            </button>
            <button
              title="Wrap lines"
              aria-pressed={wrap}
              onClick={() => setWrap(!wrap)}
            >
              <svg
                width="15"
                height="15"
                viewBox="0 0 16 16"
                fill="none"
                stroke="currentColor"
                strokeLinecap="round"
                strokeLinejoin="round"
              >
                <path d="M2 3h12M2 7h10a2.5 2.5 0 0 1 0 5H8m2-2-2 2 2 2M2 12h3" />
              </svg>
            </button>
          </>
        )}
      </div>
      {content?.image ? (
        <div className="kf-image">
          <img
            src={content.image}
            alt={file}
            onError={() =>
              set({ notice: 'Unable to decode this image.', size })
            }
          />
        </div>
      ) : text === undefined ? (
        <div className="kr-empty">{content?.notice || 'Loading preview…'}</div>
      ) : reading ? (
        <article className="kf-read">
          <MarkdownBody md={text} />
        </article>
      ) : (
        <div className="kr-code">
          <Editor
            theme={KANIVET_MONACO_THEME}
            beforeMount={installKanivetMonacoTheme}
            value={text}
            language={language}
            onMount={(value) => {
              instance.current = value;
            }}
            options={{
              readOnly: true,
              domReadOnly: true,
              automaticLayout: true,
              wordWrap: wrap ? 'on' : 'off',
              wrappingIndent: 'same',
              minimap: { enabled: false },
              scrollBeyondLastLine: false,
              links: false,
              renderLineHighlight: 'none',
              overviewRulerLanes: 0,
              hideCursorInOverviewRuler: true,
              fontFamily: "'Kanivet Mono', Menlo, monospace",
              fontSize: 13,
              lineHeight: 20,
              lineNumbersMinChars: 3,
              padding: { top: 10, bottom: 12 },
              scrollbar: {
                verticalScrollbarSize: 9,
                horizontalScrollbarSize: 9,
              },
            }}
          />
        </div>
      )}
      <footer className="ks-line kf-status">
        <span>
          {content?.image
            ? 'Image'
            : text !== undefined
              ? languageLabels[language] || language
              : 'File'}
        </span>
        {size !== undefined && (
          <small>
            {size < 1024
              ? size + ' B'
              : (size / 1024).toLocaleString(undefined, {
                  maximumFractionDigits: 1,
                }) + ' KB'}
          </small>
        )}
        <small>Read only</small>
      </footer>
    </>
  );
}
