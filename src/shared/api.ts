import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { Patch, Runtime, Settings } from './types';

export const api = {
  getSettings: () => invoke<Settings>('get_settings'),
  getDefaults: () => invoke<Settings>('get_defaults'),
  patch: (patch: Patch<Settings>) => invoke<Settings>('patch_settings', { patch }),
  reset: (section = '') => invoke<Settings>('reset_settings', { section }),
  getRuntime: () => invoke<Runtime>('get_runtime'),
  cursorPos: () => invoke<[number, number]>('cursor_pos'),
  action: (name: string) => invoke<void>('run_action', { name }),
  historyPush: () => invoke<void>('history_push'),
  contentChanged: (has: boolean) => invoke<void>('content_changed', { has }),
  timerStart: (mode: 'countdown' | 'stopwatch', minutes: number) => invoke<void>('timer_start', { mode, minutes }),
  timerPause: () => invoke<void>('timer_pause'),
  timerStop: () => invoke<void>('timer_stop'),
  openPath: (path: string) => invoke<void>('open_path', { path }),
  appInfo: () =>
    invoke<{
      version: string;
      settingsPath: string;
      logPath: string;
      defaultSaveDir: string;
      platform: string;
      monitors: number;
    }>('app_info'),
  shortcutErrors: () => invoke<string[]>('shortcut_errors'),
  checkShortcut: (accel: string) => invoke<void>('check_shortcut', { accel }),
  suspendShortcuts: (suspend: boolean) => invoke<void>('suspend_shortcuts', { suspend }),
};

export function on<T>(event: string, handler: (payload: T) => void): Promise<UnlistenFn> {
  return listen<T>(event, (e) => handler(e.payload));
}

export function errorText(e: unknown): string {
  if (typeof e === 'string') return e;
  if (e instanceof Error) return e.message;
  try {
    return JSON.stringify(e);
  } catch {
    return String(e);
  }
}
