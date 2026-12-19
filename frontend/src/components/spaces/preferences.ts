import done from './done.pcm?url&inline';
import request from './request.pcm?url&inline';
import { useSyncExternalStore } from 'react';
const key = 'kanivet.spaces.preferences.v1';
export const defaults = {
  chime: true,
  alerts: false,
  volume: 100,
  scrollSpeed: 1.5,
  scrollback: 20000,
  fontSize: 14,
  lineHeight: 1,
  cursorBlink: true,
  scrollbars: true,
  keep: true,
  groupBySpace: false,
};
export type Preferences = typeof defaults;
export function normalize(raw: Partial<Preferences>): Preferences {
  const p = { ...defaults };
  for (const k of [
    'alerts',
    'chime',
    'cursorBlink',
    'scrollbars',
    'keep',
    'groupBySpace',
  ] as const)
    if (typeof raw[k] === 'boolean') p[k] = raw[k];
  for (const [k, min, max] of [
    ['volume', 0, 100],
    ['scrollSpeed', 0.25, 5],
    ['scrollback', 1000, 100000],
    ['fontSize', 10, 24],
    ['lineHeight', 1, 1.6],
  ] as const) {
    const x = raw[k];
    if (typeof x === 'number' && Number.isFinite(x))
      p[k] = Math.max(min, Math.min(max, x));
  }
  return p;
}
let current = defaults;
export const getPreferences = () => current;
try {
  current = normalize(JSON.parse(localStorage.getItem(key) || '{}'));
} catch {}
const subscribers = new Set<() => void>();
function subscribe(fn: () => void) {
  subscribers.add(fn);
  return () => {
    subscribers.delete(fn);
  };
}
export function usePreferences() {
  return useSyncExternalStore(subscribe, () => current);
}
export function change(patch: Partial<Preferences>) {
  current = normalize({ ...current, ...patch });
  try {
    localStorage.setItem(key, JSON.stringify(current));
  } catch {}
  subscribers.forEach((fn) => fn());
}
let audio: AudioContext | undefined;
const clips = new Map<string, AudioBuffer>();
export async function playChime(attention = false, volume = current.volume) {
  if (!volume || typeof AudioContext === 'undefined') return;
  const url = attention ? request : done;
  try {
    const ctx = (audio ??= new AudioContext());
    if (ctx.state === 'suspended') await ctx.resume();
    let buffer = clips.get(url);
    if (!buffer) {
      // Herdr recordings decoded once at build preparation, stereo signed
      // 16-bit little-endian PCM. Keep native sample rates and original gain.
      const bytes = atob(url.slice(url.indexOf(',') + 1));
      buffer = ctx.createBuffer(2, bytes.length / 4, attention ? 44100 : 48000);
      for (let channel = 0; channel < 2; channel++) {
        const samples = buffer.getChannelData(channel);
        for (
          let i = 0, offset = channel * 2;
          i < samples.length;
          i++, offset += 4
        ) {
          const word =
            bytes.charCodeAt(offset) | (bytes.charCodeAt(offset + 1) << 8);
          samples[i] = ((word << 16) >> 16) / 32768;
        }
      }
      clips.set(url, buffer);
    }
    const source = ctx.createBufferSource();
    source.buffer = buffer;
    const gain = ctx.createGain();
    gain.gain.value = volume / 100;
    source.connect(gain).connect(ctx.destination);
    source.start();
  } catch (e) {
    clips.delete(url);
    console.warn('Unable to play Spaces chime', e);
  }
}
