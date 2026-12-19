import { terminalImages } from './terminalImages';
import { acceptsDrop, dropParts } from './fileDrop';
import { ProgramIcon, shortPath } from './ProgramIcon';
import { TERMINAL_FONT_FAMILY } from '../../services/terminalManager';
import { useEffect, useRef, useState } from 'react';
import { Terminal } from 'xterm';
import { FitAddon } from 'xterm-addon-fit';
import { SearchAddon } from 'xterm-addon-search';
import 'xterm/css/xterm.css';
import { bindScroll } from './terminalScroll';
import { installTerminalRenderer } from './terminalRenderer';
import { core, coreMessage, keyFor, retryDelay, type Session } from './bridge';
import {
  DotsHorizontalIcon,
  MagnifyingGlassIcon,
  Cross2Icon,
  ReloadIcon,
} from '@radix-ui/react-icons';

import { terminalTheme } from './terminalTheme';
import { usePreferences } from './preferences';

export default function SessionPane({
  session,
  onFocus,
  focused,
  insert,
  onReady,
  onInserted,
  onMenu,
}: {
  session: Session;
  onMenu: (el: HTMLElement) => void;
  onFocus: () => void;
  focused: boolean;
  onInserted: () => void;
  onReady: (key: string, ready: boolean) => void;
  insert?: { text: string };
}) {
  const prefs = usePreferences();
  const options = useRef(prefs);
  options.current = prefs;
  const [fontsReady, setFontsReady] = useState(false);
  useEffect(() => {
    let active = true;
    // xterm measures its grid at open, before the first PTY resize.
    Promise.allSettled([
      document.fonts.load('500 14px "Kanivet Mono"'),
      document.fonts.load('14px "Kanivet Symbols"', '\uE0B1'),
    ]).then(() => {
      if (active) setFontsReady(true);
    });
    return () => {
      active = false;
    };
  }, []);
  const container = useRef<HTMLDivElement>(null);
  const terminal = useRef<Terminal | null>(null);
  const search = useRef<SearchAddon | null>(null);
  const fitRef = useRef<FitAddon | null>(null);
  useEffect(() => {
    const t = terminal.current;
    if (!t) return;
    const { fontSize, lineHeight, cursorBlink, scrollback } = prefs;
    t.options = { fontSize, lineHeight, cursorBlink, scrollback };
    fitRef.current?.fit();
  }, [
    prefs.fontSize,
    prefs.lineHeight,
    prefs.cursorBlink,
    prefs.scrollback,
    prefs.scrollbars,
  ]);
  const [dropError, setDropError] = useState('');
  const [finding, find] = useState(false);
  const [error, setError] = useState('');
  const failures = useRef(0);
  const [retry, reconnect] = useState(0);
  const [ready, setReady] = useState(false);
  const { id: address, created } = session;
  useEffect(() => {
    const key = address + ':' + created;
    onReady(key, ready);
    return () => onReady(key, false);
  }, [address, created, ready, onReady]);
  useEffect(() => {
    const box = container.current;
    if (!box || !core || !fontsReady) return;
    const bridge = core;
    const id = crypto.randomUUID();
    const term = new Terminal({
      fontSize: options.current.fontSize,
      fontWeight: 500,
      fontWeightBold: 700,
      fontFamily: `"Kanivet Mono", "Kanivet Symbols", ${TERMINAL_FONT_FAMILY}`,
      lineHeight: options.current.lineHeight,
      scrollback: options.current.scrollback,
      cursorBlink: options.current.cursorBlink,
      allowProposedApi: true,
      theme: terminalTheme(),
    });
    const theme = new MutationObserver(() => {
      term.options.theme = terminalTheme();
    });
    theme.observe(document.documentElement, {
      attributeFilter: ['data-theme', 'style'],
    });

    const fit = new FitAddon();
    const finder = new SearchAddon();
    term.loadAddon(fit);
    fitRef.current = fit;
    term.loadAddon(finder);
    term.open(box);
    const images = terminalImages(term);
    const disposeRenderer = installTerminalRenderer(term, box);
    terminal.current = term;
    search.current = finder;
    let alive = true,
      connected = false;
    setReady(false);
    setError('');
    function send(action: string, value?: unknown) {
      if (alive && connected) bridge.input(id, action, value);
    }
    const stop = bridge.listen((target, event, data) => {
      if (id !== target || !alive) return;
      if (event === 'closed') {
        connected = false;
        setReady(false);
        setError(coreMessage(data));
        return;
      }
      if (event === 'ready') {
        failures.current = 0;
        connected = true;
        setReady(true);
        send('resize', { cols: term.cols, rows: term.rows });
        return;
      }
      term.write(images.translate(data), () => send('credit', data.length));
    }, id);
    const disposeScroll = bindScroll(
      term,
      send,
      () => options.current.scrollSpeed,
    );
    term.onResize((v) => send('resize', v));
    term.attachCustomKeyEventHandler((e) => {
      if (
        e.type === 'keydown' &&
        (e.metaKey || (e.ctrlKey && e.shiftKey)) &&
        e.key.toLowerCase() === 'f'
      ) {
        e.preventDefault();
        find(true);
        return false;
      }
      return true;
    });
    // Local agents read the image from the system clipboard on Ctrl+V.
    // Intercept image-only pastes before xterm consumes them as empty text.
    const pasteImage = (event: ClipboardEvent) => {
      const data = event.clipboardData;
      if (
        address.includes('/') ||
        !data ||
        data.types.includes('text/plain') ||
        !Array.from(data.files).some((file) => file.type.startsWith('image/'))
      )
        return;
      event.preventDefault();
      event.stopPropagation();
      send('input', '\x16');
    };
    box.addEventListener('paste', pasteImage, true);
    const focus = () => send('focus', true),
      blur = () => send('focus', false);
    term.textarea?.addEventListener('focus', focus);
    term.textarea?.addEventListener('blur', blur);
    const resize = () => {
      if (box && box.clientWidth > 50 && box.clientHeight > 50) fit.fit();
    };
    const observer = new ResizeObserver(resize);
    observer.observe(box);
    const start = requestAnimationFrame(() => {
      resize();
      bridge
        .request('attach', {
          id,
          terminal: address,
          cols: term.cols,
          rows: term.rows,
        })
        .catch((e) => {
          if (alive) setError(coreMessage(e));
        });
    });
    return () => {
      alive = false;
      cancelAnimationFrame(start);
      box.removeEventListener('paste', pasteImage, true);
      disposeScroll();
      images.dispose();
      disposeRenderer();
      theme.disconnect();
      observer.disconnect();
      stop();
      bridge.input(id, 'detach');
      term.dispose();
      fitRef.current = null;
      terminal.current = null;
      search.current = null;
    };
  }, [address, created, retry, fontsReady]);
  useEffect(() => {
    if (!error) return;
    const handle = window.setTimeout(() => {
      failures.current++;
      reconnect((x) => x + 1);
    }, retryDelay(failures.current));
    return () => clearTimeout(handle);
  }, [error, retry]);
  useEffect(() => {
    if (focused && ready && !finding) terminal.current?.focus();
  }, [focused, ready, finding]);
  useEffect(() => {
    if (insert && terminal.current && ready) {
      terminal.current.focus();
      terminal.current.paste(insert.text);
      onInserted();
    }
  }, [insert]);
  return (
    <div
      data-session-key={ready ? keyFor(session) : undefined}
      className={'ks-pane ' + (focused ? 'is-focused' : '')}
      onDragOverCapture={(e) => {
        if (!acceptsDrop(e.dataTransfer)) return;
        e.preventDefault();
        e.stopPropagation();
        e.dataTransfer.dropEffect = 'copy';
      }}
      onDropCapture={async (e) => {
        if (!acceptsDrop(e.dataTransfer)) return;
        e.preventDefault();
        e.stopPropagation();
        setDropError('');
        const term = terminal.current;
        if (!term || !ready || error)
          return setDropError('Wait for the session to connect and drop again');
        onFocus();
        term.focus();
        try {
          const parts = await dropParts(e.dataTransfer, !!session.machine);
          if (term !== terminal.current) return;
          if (session.program === 'codex') {
            for (const part of parts) term.paste(part);
          } else term.paste(parts.join(''));
        } catch (reason) {
          if (term === terminal.current)
            setDropError(
              reason instanceof Error
                ? reason.message
                : 'Could not read the file',
            );
        }
      }}
      onMouseDown={onFocus}
      onFocus={onFocus}
    >
      <div className="ks-line ks-path">
        <ProgramIcon program={session.program} />
        <b>
          {session.program === 'shell'
            ? session.title
            : session.program === 'codex'
              ? 'Codex'
              : session.program === 'claude'
                ? 'Claude Code'
                : session.program}
        </b>
        <span title={session.cwd}>{shortPath(session.cwd)}</span>
        {session.machine && <small>{session.machine}</small>}
        <button
          title="Session actions"
          aria-haspopup="dialog"
          onClick={(e) => onMenu(e.currentTarget)}
        >
          <DotsHorizontalIcon />
        </button>
        <button title="Find in terminal" onClick={() => find(!finding)}>
          <MagnifyingGlassIcon />
        </button>
      </div>
      {finding && (
        <div className="ks-line ks-find">
          <input
            autoFocus
            placeholder="Find in terminal"
            onKeyDown={(e) => {
              if (e.key === 'Escape') find(false);
              if (e.key === 'Enter') {
                const value = e.currentTarget.value;
                if (e.shiftKey) search.current?.findPrevious(value);
                else search.current?.findNext(value);
              }
            }}
          />
          <button onClick={() => find(false)}>
            <Cross2Icon />
          </button>
        </div>
      )}
      <div
        className={prefs.scrollbars ? 'ks-xterm' : 'ks-xterm ks-hide-scroll'}
        onKeyDown={(e) => e.stopPropagation()}
      >
        {/* FitAddon measures its parent including padding. Give it only the usable area. */}
        <div className="ks-terminal-host" ref={container} />
      </div>
      {dropError && (
        <div className="ks-line ks-connection" role="alert">
          {dropError}
          <button aria-label="Dismiss" onClick={() => setDropError('')}>
            <Cross2Icon />
          </button>
        </div>
      )}
      {(!ready || error) && (
        <div className="ks-line ks-connection">
          {error || 'Connecting to session…'}
          {error && (
            <button onClick={() => reconnect((x) => x + 1)}>
              <ReloadIcon />
              Reconnect
            </button>
          )}
        </div>
      )}
    </div>
  );
}
