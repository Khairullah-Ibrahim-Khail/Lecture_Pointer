// Mirrors src-tauri/src/settings.rs and the Runtime struct in lib.rs.

export type Tool =
  | 'pen'
  | 'highlighter'
  | 'line'
  | 'arrow'
  | 'double-arrow'
  | 'rect'
  | 'ellipse'
  | 'circle'
  | 'triangle'
  | 'diamond'
  | 'star'
  | 'hexagon'
  | 'callout'
  | 'text'
  | 'marker'
  | 'stamp'
  | 'laser'
  | 'eraser'
  | 'select';

export type Fill = 'none' | 'tint' | 'solid';
export type StampKind = 'check' | 'cross' | 'star' | 'question' | 'exclaim' | 'heart';

export type MarkerStyle = 'circle' | 'square' | 'pin' | 'outline' | 'badge';
export type MarkerFormat = '123' | 'ABC' | 'abc' | 'roman';
export type TrailStyle = 'flame' | 'smoke' | 'comet' | 'sparkle' | 'bubbles' | 'confetti' | 'rainbow' | 'line' | 'electric';
export type HighlightShape = 'circle' | 'ring' | 'square' | 'glow' | 'pulse' | 'target' | 'dot';

export interface Settings {
  highlight: {
    enabled: boolean;
    shape: HighlightShape;
    size: number;
    color: string;
    opacity: number;
    ringWidth: number;
    clicks: boolean;
    leftColor: string;
    rightColor: string;
    middleColor: string;
  };
  spotlight: { enabled: boolean; shape: 'circle' | 'square'; radius: number; dim: number; color: string; soft: boolean };
  magnifier: {
    enabled: boolean;
    zoom: number;
    width: number;
    height: number;
    round: boolean;
    borderColor: string;
    borderWidth: number;
  };
  keystrokes: {
    enabled: boolean;
    mode: 'all' | 'shortcuts';
    position: 'bottom' | 'top' | 'bottom-left' | 'bottom-right';
    size: number;
    durationMs: number;
    style: 'dark' | 'light' | 'accent';
  };
  extras: {
    trail: boolean;
    trailStyle: TrailStyle;
    trailColor: string;
    trailSize: number;
    trailLength: number;
    trailIdle: boolean;
    crosshair: boolean;
    crosshairColor: string;
    clock: boolean;
    clockPosition: Corner;
  };
  pen: {
    tool: Tool;
    color: string;
    width: number;
    fontSize: number;
    fill: Fill;
    dashed: boolean;
    rounded: boolean;
    cornerRadius: number;
    smoothing: number;
    fadeSeconds: number;
    stamp: StampKind;
    palette: string[];
    laserColor: string;
    markerStyle: MarkerStyle;
    markerFormat: MarkerFormat;
    markerAutoColor: boolean;
    markerStart: number;
  };
  board: { pattern: 'plain' | 'grid' | 'lines' | 'dots'; whiteColor: string; blackColor: string };
  timer: { minutes: number; position: Corner | 'center'; sound: boolean; size: number };
  shortcuts: Record<ShortcutAction, string>;
  general: {
    autostart: boolean;
    showToolbarOnStart: boolean;
    saveFolder: string;
    copyAfterSave: boolean;
    clearOnExitDraw: boolean;
    compactToolbar: boolean;
    toolbarPos: [number, number] | null;
  };
}

type Corner = 'top-left' | 'top-right' | 'bottom-left' | 'bottom-right';

export type ShortcutAction =
  | 'draw'
  | 'highlight'
  | 'spotlight'
  | 'magnifier'
  | 'keystrokes'
  | 'laser'
  | 'whiteboard'
  | 'blackboard'
  | 'freeze'
  | 'clear'
  | 'hide'
  | 'toolbar'
  | 'screenshot'
  | 'timer';

interface TimerState {
  active: boolean;
  mode: 'countdown' | 'stopwatch';
  endAt: number;
  startedAt: number;
  paused: boolean;
  pausedValue: number;
  totalMs: number;
}

export interface Runtime {
  drawing: boolean;
  board: 'none' | 'white' | 'black';
  hidden: boolean;
  frozen: boolean;
  page: number;
  pages: number;
  toolbar: boolean;
  timer: TimerState;
}

export interface Toast {
  kind: 'ok' | 'error' | 'info';
  text: string;
  path?: string | null;
}

export type KeyOut = { kind: 'combo' | 'key' | 'text'; label: string };

/** Deep partial, for settings patches. */
export type Patch<T> = { [K in keyof T]?: T[K] extends object ? (T[K] extends unknown[] ? T[K] : Patch<T[K]>) : T[K] };
