import type { Terminal, IMarker } from 'xterm';

// xterm 5 ignores APC. Route Kitty graphics through a private OSC handler so
// the cursor position is sampled in parser order, even during a batched repaint.
const osc = 77551;
const prefix = new TextEncoder().encode('\x1b]' + osc + ';');
const encoder = new TextEncoder();
const maxChars = 8 * 1024 * 1024;

export function terminalImages(term: Terminal) {
  let tail = new Uint8Array(0);
  let pending:
    | { id: number; cols: number; rows: number; parts: string[]; size: number }
    | undefined;
  const markers = new Map<number, IMarker>();
  function clear() {
    pending = undefined;
    for (const marker of markers.values()) marker.dispose();
    markers.clear();
  }

  function handle(data: string) {
    const split = data.indexOf(';');
    const header = split < 0 ? data : data.slice(0, split);
    if (header.length > 256) return;
    const args = new URLSearchParams(header.replace(/,/g, '&'));
    const action = args.get('a');
    const id = Number(args.get('i'));
    if (action === 'd') {
      const mode = args.get('d')?.toLowerCase() || 'a';
      if (mode === 'a') clear();
      if (mode === 'i') markers.get(id)?.dispose();
      return;
    }
    if (action || args.has('f')) {
      pending = undefined;
      // Only inline PNGs. Never resolve a terminal-provided filename or URL.
      if (
        action !== 'T' ||
        args.get('f') !== '100' ||
        (args.get('t') || 'd') !== 'd'
      )
        return;
      const cols = Number(args.get('c'));
      const rows = Number(args.get('r'));
      if (
        ![cols, rows, id].every(Number.isSafeInteger) ||
        cols < 1 ||
        rows < 1 ||
        cols > term.cols ||
        rows > term.rows
      )
        return;
      pending = { id, cols, rows, parts: [], size: 0 };
    }
    if (!pending || split < 0) return;
    const chunk = data.slice(split + 1);
    pending.size += chunk.length;
    if (
      pending.size > maxChars ||
      pending.parts.length >= 4096 ||
      !/^[A-Za-z0-9+/]+={0,2}$/.test(chunk)
    ) {
      pending = undefined;
      return;
    }
    pending.parts.push(chunk);
    if (args.get('m') === '1') return;
    const image = pending;
    pending = undefined;
    const png = image.parts.join('');
    if (
      !png.startsWith('iVBORw0KGgoAAAANSUhEUg') ||
      !/^.{22}[A-Za-z0-9+/]{10}/.test(png)
    )
      return;
    const bytes = Uint8Array.from(atob(png.slice(0, 32)), (c) =>
      c.charCodeAt(0),
    );
    const dimensions = new DataView(bytes.buffer);
    if (dimensions.getUint32(16) * dimensions.getUint32(20) > 16000000) return;
    markers.get(image.id)?.dispose();
    if (markers.size >= 16) markers.values().next().value?.dispose();
    const marker = term.registerMarker();
    if (!marker) return;
    markers.set(image.id, marker);
    marker.onDispose(() => markers.delete(image.id));
    const img = document.createElement('img');
    img.src = 'data:image/png;base64,' + png;
    img.alt = 'Screenshot preview';
    img.draggable = false;
    img.style.cssText =
      'display:block;width:100%;height:100%;object-fit:contain;pointer-events:none';
    if (term.buffer.active.type === 'alternate') {
      // xterm hides all decorations in the alternate buffer. Codex uses
      // this buffer by default, with placements in viewport coordinates.
      const screen = term.element!.querySelector<HTMLElement>('.xterm-screen')!;
      const column = term.buffer.active.cursorX;
      const row = term.buffer.active.cursorY;
      img.style.position = 'absolute';
      img.style.zIndex = '7';
      const position = () => {
        img.style.left = (column / term.cols) * 100 + '%';
        img.style.top = (row / term.rows) * 100 + '%';
        img.style.width = (image.cols / term.cols) * 100 + '%';
        img.style.height = (image.rows / term.rows) * 100 + '%';
      };
      position();
      screen.appendChild(img);
      const resize = term.onResize(position);
      const switchBuffer = term.buffer.onBufferChange(() => marker.dispose());
      marker.onDispose(() => {
        resize.dispose();
        switchBuffer.dispose();
        img.remove();
      });
      return;
    }
    const decoration = term.registerDecoration({
      marker,
      x: term.buffer.active.cursorX,
      width: image.cols,
      height: image.rows,
      layer: 'top',
    });
    if (!decoration) {
      marker.dispose();
      return;
    }
    decoration.onRender((element) => {
      if (img.parentNode !== element) element.replaceChildren(img);
    });
  }
  const hook = term.parser.registerOscHandler(osc, (data) => {
    handle(data);
    return true;
  });

  function translate(input: Uint8Array | string) {
    if (typeof input === 'string' && !tail.length && !input.includes('\x1b'))
      return input;
    let bytes = typeof input === 'string' ? encoder.encode(input) : input;
    if (tail.length) {
      const joined = new Uint8Array(tail.length + bytes.length);
      joined.set(tail);
      joined.set(bytes, tail.length);
      bytes = joined;
      tail = new Uint8Array(0);
    }
    // Most output is ANSI text. Search for "_" instead of visiting every
    // escape in a full-screen repaint. Hold only an incomplete APC prefix.
    let end = bytes.length;
    if (bytes[end - 1] === 27) end--;
    else if (bytes[end - 2] === 27 && bytes[end - 1] === 95) end -= 2;
    if (end < bytes.length) tail = bytes.slice(end);
    const starts: number[] = [];
    for (let i = bytes.indexOf(95, 1); i >= 0; i = bytes.indexOf(95, i + 1)) {
      if (bytes[i - 1] === 27 && bytes[i + 1] === 71) starts.push(i - 1);
    }
    if (!starts.length)
      return end === bytes.length ? bytes : bytes.subarray(0, end);
    const out = new Uint8Array(end + starts.length * (prefix.length - 3));
    let offset = 0,
      last = 0;
    for (const start of starts) {
      out.set(bytes.subarray(last, start), offset);
      offset += start - last;
      out.set(prefix, offset);
      offset += prefix.length;
      last = start + 3;
    }
    out.set(bytes.subarray(last, end), offset);
    return out;
  }
  return {
    translate,
    dispose() {
      hook.dispose();
      clear();
    },
  };
}
