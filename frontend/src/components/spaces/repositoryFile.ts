const language: Record<string, string> = {
  ts: 'typescript',
  tsx: 'typescript',
  js: 'javascript',
  jsx: 'javascript',
  mjs: 'javascript',
  cjs: 'javascript',
  py: 'python',
  sh: 'shell',
  yaml: 'yaml',
  yml: 'yaml',
  json: 'json',
  go: 'go',
  rs: 'rust',
  css: 'css',
  html: 'html',
  xml: 'xml',
  sql: 'sql',
  ini: 'ini',
  md: 'markdown',
  markdown: 'markdown',
  jsonc: 'json',
  svg: 'xml',
  bash: 'shell',
  zsh: 'shell',
  dockerfile: 'dockerfile',
  mts: 'typescript',
  cts: 'typescript',
  gitignore: 'ini',
};

export function fileLanguage(file: string) {
  const name = file.slice(file.lastIndexOf('/') + 1).toLowerCase();
  const ext = name.startsWith('dockerfile.')
    ? 'dockerfile'
    : name.split('.').pop()!;
  return Object.prototype.hasOwnProperty.call(language, ext)
    ? language[ext]
    : 'plaintext';
}

export function fileDrag(root: string | undefined, file: string) {
  if (!root) return { draggable: false };
  return {
    draggable: true,
    onDragStart(e: React.DragEvent) {
      const path = root.replace(/\\/g, '/') + '/' + file;
      e.dataTransfer.effectAllowed = 'copy';
      e.dataTransfer.setData(
        'text/uri-list',
        'file://' + path.split('/').map(encodeURIComponent).join('/'),
      );
      e.dataTransfer.setData('text/plain', path);
    },
  };
}
