import { useEffect } from 'react';
import { core } from './bridge';

export function useSpacesShortcut(toggle: () => void) {
  useEffect(() => {
    if (!core) return;
    function handle(event: KeyboardEvent) {
      if (
        !event.metaKey ||
        event.ctrlKey ||
        event.shiftKey ||
        event.altKey ||
        event.key.toLowerCase() !== 's' ||
        event.defaultPrevented ||
        event.isComposing ||
        (event.target instanceof Element &&
          event.target.closest('.yaml-editor-container'))
      )
        return;

      // Capture before xterm consumes the key or a cluster action handles it.
      event.preventDefault();
      event.stopImmediatePropagation();
      if (
        !event.repeat &&
        !document.querySelector('dialog[open], [aria-modal="true"]')
      )
        toggle();
    }
    window.addEventListener('keydown', handle, true);
    return () => window.removeEventListener('keydown', handle, true);
  }, [toggle]);
}
