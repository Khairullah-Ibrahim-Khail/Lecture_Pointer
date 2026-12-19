import { useEffect, useState } from 'react';
import { api, on } from './api';
import type { Runtime, Settings, Toast } from './types';

/** Settings and run-time state, kept in step with every other window. */
export function useLive() {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [runtime, setRuntime] = useState<Runtime | null>(null);
  useEffect(() => {
    const offs: Promise<() => void>[] = [on<Settings>('lp://settings', setSettings), on<Runtime>('lp://runtime', setRuntime)];
    void api.getSettings().then(setSettings);
    void api.getRuntime().then(setRuntime);
    return () => offs.forEach((p) => void p.then((f) => f()));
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
