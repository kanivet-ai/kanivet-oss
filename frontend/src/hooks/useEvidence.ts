import { useCallback, useEffect, useRef, useState } from 'react';

// Only the latest query may publish. Poll after completion so a slow request
// cannot be starved by its own refresh timer.
export function useEvidence<T>(read: (signal: AbortSignal, publish: (value: T) => void) => Promise<T>, delay: number) {
  const active = useRef<AbortController | null>(null);
  const [snapshot, setSnapshot] = useState<{ read: typeof read; value: T }>();
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout>>();
  const load = useCallback(async () => {
    clearTimeout(timer.current);
    active.current?.abort();
    const controller = new AbortController();
    active.current = controller;
    const { signal } = controller;
    const publish = (value: T) => {
      if (!signal.aborted) setSnapshot({ read, value });
    };
    setLoading(true);
    setError(null);
    try {
      const value = await read(signal, (partial) => {
        if (!signal.aborted) setSnapshot((old) => (old?.read === read ? old : { read, value: partial }));
      });
      publish(value);
    } catch (e) {
      if (!signal.aborted) setError(e instanceof Error ? e.message : 'Update failed');
    } finally {
      if (!signal.aborted) {
        setLoading(false);
        active.current = null;
        if (delay)
          timer.current = setTimeout(() => {
            if (!document.hidden) void load();
          }, delay);
      }
    }
  }, [read, delay]);
  useEffect(() => {
    void load();
    const resume = () => {
      if (!document.hidden && !active.current && delay) void load();
    };
    document.addEventListener('visibilitychange', resume);
    return () => {
      document.removeEventListener('visibilitychange', resume);
      clearTimeout(timer.current);
      active.current?.abort();
    };
  }, [load, delay]);
  return { data: snapshot?.read === read ? snapshot.value : null, loading, error, load };
}
