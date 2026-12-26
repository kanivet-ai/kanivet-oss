/**
 * Mirrors window focus onto <html data-window-inactive> so stylesheets can
 * pause looping animations. A window covered by another app still counts as
 * visible, so Chromium keeps drawing them at the display's refresh rate.
 */
export function trackWindowFocus(win: Window = window): () => void {
  const root = win.document.documentElement;
  const update = () =>
    root.toggleAttribute('data-window-inactive', !win.document.hasFocus());
  update();
  win.addEventListener('focus', update);
  win.addEventListener('blur', update);
  return () => {
    win.removeEventListener('focus', update);
    win.removeEventListener('blur', update);
  };
}
