import { core } from './bridge';

async function localPath(file: File) {
  // Electron 28 supplies the native path for Finder drops.
  const path = (file as File & { path?: string }).path;
  if (
    path &&
    !/\/TemporaryItems\/NSIRD_[^/]+\//.test(path) &&
    !/^\/(?:private\/)?var\/folders\/[^/]+\/[^/]+\/T\/.*\.(png|jpe?g)$/i.test(
      path,
    )
  ) {
    if (/[\x00-\x1f\x7f-\x9f]/.test(path))
      throw Error('Unsupported control character in file path');
    return path;
  }
  if (!core || file.size > 32 * 1024 * 1024)
    throw Error('Drop a local file or a screenshot up to 32 MB');
  // Read before macOS removes the floating screenshot thumbnail.
  const bytes = new Uint8Array(await file.arrayBuffer());
  return core.request<string>('stageScreenshot', { bytes });
}

export async function droppedText(files: File[]) {
  const paths = await Promise.all(files.map(localPath));
  return (
    paths
      .map((path) =>
        /^[\w./-]+$/.test(path)
          ? path
          : "'" + path.replace(/'/g, "'\\''") + "'",
      )
      .join(' ') + ' '
  );
}
