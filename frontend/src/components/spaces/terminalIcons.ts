// Adapted from Herdr's terminal.rs. Allow an icon to extend into a following
// blank, but keep the terminal buffer, cursor positions and selection intact.
export function iconBox(
  width: number,
  height: number,
  blank: boolean,
  separator: boolean,
) {
  if (separator) return { x: 0, y: 0, width: 1, height: 1 };
  // Express dimensions in cells. JetBrains Mono at 14px has an 8.4 × 18px cell.
  const scale = Math.min((blank ? 1.5 : 0.9) / width, 0.72 / height);
  return {
    x: Math.max(0, (1 - width * scale) / 2),
    y: (1 - height * scale) / 2,
    width: width * scale,
    height: height * scale,
  };
}

const icon = /[\uE000-\uF8FF\u{F0000}-\u{FFFFD}]/u;
const svg = 'http://www.w3.org/2000/svg';

export function fitTerminalIcons(box: HTMLElement, columns: () => number) {
  const rows = box.querySelector('.xterm-rows');
  const ctx = document.createElement('canvas').getContext('2d');
  if (!rows || !ctx) return;
  ctx.font = '100px "Kanivet Symbols"';
  const metrics = new Map<string, TextMetrics>();

  const templates = new Map<string, HTMLElement>();
  let grid = '';
  function draw(row: HTMLElement) {
    if (!icon.test(row.textContent || '')) return;
    const cw = parseFloat(row.style.width) / columns();
    const ch = parseFloat(row.style.height);
    if (!cw || !ch) return;
    const size = cw + 'x' + ch;
    if (grid !== size) {
      grid = size;
      templates.clear();
    }
    for (const run of row.children) {
      const text = run.textContent || '';
      if (run.childElementCount || !icon.test(text)) continue;
      const parts = text.split(/([\uE000-\uF8FF\u{F0000}-\u{FFFFD}])/u);
      const content = document.createDocumentFragment();
      parts.forEach((char, i) => {
        if (!char) return;
        if (i % 2 === 0) {
          content.append(char);
          return;
        }
        const next =
          parts[i + 1]?.[0] ||
          parts[i + 2] ||
          run.nextElementSibling?.textContent?.[0];
        const key = char + (!next || !next.trim());
        const template = templates.get(key);
        if (template) {
          content.append(template.cloneNode(true));
          return;
        }
        const bounds = metrics.get(char) ?? ctx!.measureText(char);
        metrics.set(char, bounds);
        const w = bounds.actualBoundingBoxLeft + bounds.actualBoundingBoxRight;
        const h =
          bounds.actualBoundingBoxAscent + bounds.actualBoundingBoxDescent;
        if (!w || !h) {
          content.append(char);
          return;
        }
        const rect = iconBox(
          w / cw,
          h / ch,
          !next || !next.trim(),
          /[\uE0B0-\uE0B3]/.test(char),
        );
        const cell = document.createElement('i');
        cell.className = 'ks-symbol';
        cell.style.width = cw + 'px';
        const image = document.createElementNS(svg, 'svg');
        image.setAttribute(
          'viewBox',
          [
            -bounds.actualBoundingBoxLeft,
            -bounds.actualBoundingBoxAscent,
            w,
            h,
          ].join(' '),
        );
        image.setAttribute('preserveAspectRatio', 'none');
        image.style.left = rect.x * 100 + '%';
        image.style.top = rect.y * 100 + '%';
        image.style.width = rect.width * 100 + '%';
        image.style.height = rect.height * 100 + '%';
        const glyph = document.createElementNS(svg, 'text');
        glyph.textContent = char;
        image.append(glyph);
        cell.append(image);
        if (templates.size < 512) templates.set(key, cell);
        content.append(cell);
      });
      run.replaceChildren(content);
    }
  }

  // xterm replaces each dirty row, including cursor-only and selection repaints.
  const observer = new MutationObserver((records) => {
    for (const { target } of records) {
      if (target instanceof HTMLElement && target.parentElement === rows)
        draw(target);
    }
  });
  observer.observe(rows, { childList: true, subtree: true });
  return observer;
}
