import { core, terminalDraft } from './bridge';

export function acceptsDrop(data: DataTransfer) {
  return (
    data.types.some((t) =>
      ['Files', 'text/uri-list', 'text/plain'].includes(t),
    ) || Array.from(data.items).some((item) => item.kind === 'file')
  );
}

async function localPath(file: File) {
  const path =
    (file as File & { path?: string }).path || core?.filePath?.(file);
  // A floating macOS screenshot can disappear as soon as the drag ends.
  if (
    path &&
    !/\/\.?TemporaryItems\/NSIRD_[^/]+\//i.test(path) &&
    !/^\/(?:private\/)?var\/folders\/[^/]+\/[^/]+\/T\/.*\.(png|jpe?g)$/i.test(
      path,
    )
  )
    return path;
  if (!core || file.size > 32 * 1024 * 1024)
    throw Error('Drop a local file or a screenshot up to 32 MB');
  const bytes = new Uint8Array(await file.arrayBuffer());
  return core.request<string>('stageScreenshot', { bytes });
}

function quote(path: string) {
  if (!path || /[\x00-\x1f\x7f-\x9f\u2028\u2029]/.test(path))
    throw Error('Unsupported character in file path');
  return /^[\w./-]+$/.test(path)
    ? path
    : "'" + path.replace(/'/g, "'\\''") + "'";
}

// Read the drag store synchronously. Browsers revoke it after the drop handler.
export async function dropParts(data: DataTransfer, remote: boolean) {
  const files = Array.from(data.files);
  if (!files.length) {
    for (const item of Array.from(data.items)) {
      const file = item.kind === 'file' && item.getAsFile();
      if (file) files.push(file);
    }
  }
  const urls = data
    .getData('text/uri-list')
    .split(/\r?\n/)
    .filter((s) => s && !s.startsWith('#'));
  if (files.length || urls.some((u) => /^file:/i.test(u))) {
    if (remote) throw Error('File drops require a local session');
    const paths = files.length
      ? await Promise.all(files.map(localPath))
      : urls.map((u) => {
          const url = new URL(u);
          if (url.protocol !== 'file:' || url.host)
            throw Error('Drop a local file');
          return decodeURIComponent(url.pathname);
        });
    // Codex detects an image when its path is a paste event of its own.
    return paths.map((path) => quote(path) + ' ');
  }
  const text = terminalDraft(urls.join(' ') || data.getData('text/plain'));
  if (!text.trim()) throw Error('Drop a saved file, screenshot, link or text');
  return [text];
}
