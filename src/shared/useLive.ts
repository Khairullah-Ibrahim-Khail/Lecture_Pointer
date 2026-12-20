import { useEffect, useState } from 'react';
import { api, on } from './api';
import type { Runtime, Settings, Toast } from './types';

/** Settings and run-time state, kept in step with every other window. */
export function useLive() {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [runtime, setRuntime] = useState<Runtime | null>(null);
  useEffect(() => {
    let alive = true;
    const offs: Promise<() => void>[] = [on<Settings>('lp://settings', setSettings), on<Runtime>('lp://runtime', setRuntime)];
    // Ask until the app answers: a request sent while the app is still starting
    // can fail or never return, and the window must not stay empty.
    const load = async (attempt: number) => {
      try {
        const [s, r] = await Promise.race([
          Promise.all([api.getSettings(), api.getRuntime()]),
          new Promise<never>((_, fail) => window.setTimeout(() => fail(new Error('no answer')), 2000)),
        ]);
        if (alive) {
          setSettings(s);
          setRuntime(r);
        }
      } catch {
        if (alive && attempt < 60) window.setTimeout(() => void load(attempt + 1), 300);
      }
    };
    void load(0);
    return () => {
      alive = false;
      offs.forEach((p) => void p.then((f) => f()));
    };
  }, []);
  return { settings, runtime, setSettings };
}

export function useToasts(ms = 5200) {
  const [toasts, setToasts] = useState<(Toast & { id: number })[]>([]);
  useEffect(() => {
    let n = 0;
    const off = on<Toast>('lp://toast', (t) => {
      const id = ++n;
      setToasts((list) => [...list.slice(-2), { ...t, id }]);
      window.setTimeout(() => setToasts((list) => list.filter((x) => x.id !== id)), ms);
    });
    return () => void off.then((f) => f());
  }, [ms]);
  const dismiss = (id: number) => setToasts((list) => list.filter((x) => x.id !== id));
  return { toasts, dismiss };
}
