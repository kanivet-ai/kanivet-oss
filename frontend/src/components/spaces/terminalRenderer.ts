import type { Terminal } from 'xterm';
import { WebglAddon } from 'xterm-addon-webgl';
import { fitTerminalIcons } from './terminalIcons';

export function installTerminalRenderer(term: Terminal, box: HTMLElement) {
  let gpu: WebglAddon | undefined;
  let observer: MutationObserver | undefined;
  function fallback() {
    gpu?.dispose();
    gpu = undefined;
    observer = fitTerminalIcons(box, () => term.cols);
    term.refresh(0, term.rows - 1);
  }
  try {
    gpu = new WebglAddon();
    gpu.onContextLoss(fallback);
    term.loadAddon(gpu);
  } catch {
    fallback();
  }
  return () => {
    observer?.disconnect();
    // Disposing the addon restores the DOM renderer and needs a live core.
    gpu?.dispose();
  };
}
