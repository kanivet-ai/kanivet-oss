import { buildXtermTheme } from '../../services/terminalManager';
import palette from './atom-one-dark.json';

const { background, foreground, selection, cursor, ansi } = palette;
const dark = {
  background,
  foreground,
  cursor,
  cursorAccent: background,
  selectionBackground: selection,
  black: ansi[0],
  red: ansi[1],
  green: ansi[2],
  yellow: ansi[3],
  blue: ansi[4],
  magenta: ansi[5],
  cyan: ansi[6],
  white: ansi[7],
  brightBlack: ansi[8],
  brightRed: ansi[9],
  brightGreen: ansi[10],
  brightYellow: ansi[11],
  brightBlue: ansi[12],
  brightMagenta: ansi[13],
  brightCyan: ansi[14],
  brightWhite: ansi[15],
};

export function terminalTheme() {
  return document.documentElement.dataset.theme === 'light'
    ? buildXtermTheme()
    : dark;
}
