// The per-monitor overlay: drawing tools, pointer effects, keystrokes,
// timer, clock, boards and frozen screen.

import { getCurrentWindow } from '@tauri-apps/api/window';
import { api, on } from '../shared/api';
import type { KeyOut, Runtime, Settings, Tool } from '../shared/types';
import {
  boxFrom,
  circleFrom,
  drawSelection,
  drawShape,
  fadeAlpha,
  hitTest,
  isExpired,
  markerLabel,
  measureText,
  moveShape,
  newId,
  nextMarkerNumber,
  pick,
  simplify,
  snap45,
  textFont,
  withAlpha,
  type Shape,
} from './engine';
import { Trail } from './trail';
import './overlay.css';

const win = getCurrentWindow();
const label = win.label;
const isPrimary = label === 'overlay-0';

// ------------------------------------------------------------------ DOM

const root = document.getElementById('root')!;
root.innerHTML = `
  <div id="board"></div>
  <img id="frozen" alt="" />
  <canvas id="ink"></canvas>
  <canvas id="live"></canvas>
  <canvas id="trailfx"></canvas>
  <div id="fx">
    <div id="spot"></div>
    <div id="cross-h"></div><div id="cross-v"></div>
    <div id="halo"></div>
    <div id="clicks"></div>
    <div id="keys"></div>
    <div id="clock"></div>
    <div id="timer"><span class="t-label"></span><span class="t-value"></span><div class="t-bar"><i></i></div></div>
    <div id="page"></div>
    <div id="badge"></div>
  </div>
  <textarea id="textedit" spellcheck="false"></textarea>
`;
const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const boardEl = $('board');
const frozenEl = $<HTMLImageElement>('frozen');
const ink = $<HTMLCanvasElement>('ink');
const live = $<HTMLCanvasElement>('live');
const inkCtx = ink.getContext('2d')!;
// Low-latency canvas for the stroke being drawn right now.
const liveCtx = (live.getContext('2d', { desynchronized: true }) ?? live.getContext('2d'))!;
const trailFx = new Trail($<HTMLCanvasElement>('trailfx'));
const spot = $('spot');
const crossH = $('cross-h');
const crossV = $('cross-v');
const halo = $('halo');
const clicks = $('clicks');
const keysEl = $('keys');
const clockEl = $('clock');
const timerEl = $('timer');
const pageEl = $('page');
const badge = $('badge');
const textEdit = $<HTMLTextAreaElement>('textedit');

// ------------------------------------------------------------------ state

let S: Settings | null = null;
let R: Runtime | null = null;
const layers = new Map<string, Shape[]>();
interface Action {
  layer: string;
  before: Shape[];
  after: Shape[];
}
const undoStack: Action[] = [];
const redoStack: Action[] = [];

let origin = { x: 0, y: 0 };
let dpr = window.devicePixelRatio || 1;
let cursor: { x: number; y: number; inside: boolean } = { x: -9999, y: -9999, inside: false };
let reportedContent = false;
let selectedId: number | null = null;

function layerKey(): string {
  if (R && R.board !== 'none') return `board:${R.page}`;
  return 'screen';
}
function shapes(key = layerKey()): Shape[] {
  return layers.get(key) ?? [];
}
function setLayer(key: string, list: Shape[]) {
  layers.set(key, list);
}

/** Record a change so it can be undone, then redraw. */
function commit(before: Shape[], after: Shape[], key = layerKey()) {
  setLayer(key, after);
  undoStack.push({ layer: key, before, after });
  if (undoStack.length > 300) undoStack.shift();
  redoStack.length = 0;
  void api.historyPush();
  redrawInk();
  reportContent();
}

function undo() {
  const a = undoStack.pop();
  if (!a) return;
  redoStack.push(a);
  const now = Date.now();
  setLayer(a.layer, a.before.filter((s) => !isExpired(s, now)));
  selectedId = null;
  redrawInk();
  reportContent();
}

function redo() {
  const a = redoStack.pop();
  if (!a) return;
  undoStack.push(a);
  const now = Date.now();
  setLayer(a.layer, a.after.filter((s) => !isExpired(s, now)));
  redrawInk();
  reportContent();
}

function clearLayer() {
  const key = layerKey();
  const before = shapes(key);
  if (before.length === 0) return;
  selectedId = null;
  commit(before, [], key);
}

function reportContent() {
  const has = shapes('screen').length > 0;
  if (has !== reportedContent) {
    reportedContent = has;
    void api.contentChanged(has);
  }
}

// ------------------------------------------------------------------ sizing

async function measure() {
  try {
    const p = await win.outerPosition();
    origin = { x: p.x, y: p.y };
  } catch {
    /* keep last */
  }
  dpr = window.devicePixelRatio || 1;
  for (const c of [ink, live]) {
    c.width = Math.round(window.innerWidth * dpr);
    c.height = Math.round(window.innerHeight * dpr);
  }
  trailFx.resize(window.innerWidth, window.innerHeight, dpr);
  redrawInk();
  redrawLive();
}
window.addEventListener('resize', () => void measure());
void win.onMoved(() => void measure());
void win.onScaleChanged(() => void measure());

function toLocal(px: number, py: number) {
  const x = (px - origin.x) / dpr;
  const y = (py - origin.y) / dpr;
  return { x, y, inside: x >= 0 && y >= 0 && x < window.innerWidth && y < window.innerHeight };
}

// ------------------------------------------------------------------ rendering

let animating = false;

function redrawInk() {
  const now = Date.now();
  inkCtx.setTransform(1, 0, 0, 1, 0, 0);
  inkCtx.clearRect(0, 0, ink.width, ink.height);
  inkCtx.setTransform(dpr, 0, 0, dpr, 0, 0);
  if (R?.hidden) return;
  const list = shapes();
  let fading = false;
  for (const s of list) {
    if (s.id === dragging?.id) continue;
    if (erasing.has(s.id)) continue;
    const a = fadeAlpha(s, now);
    if (s.fadeMs) fading = true;
    drawShape(inkCtx, s, a);
  }
  if (fading) startAnimation();
}

/** Remove expired fading shapes (not an undoable change). */
function sweepExpired() {
  const now = Date.now();
  let changed = false;
  for (const [k, list] of layers) {
    if (list.some((s) => isExpired(s, now))) {
      layers.set(
        k,
        list.filter((s) => !isExpired(s, now)),
      );
      changed = true;
    }
  }
  if (changed) {
    redrawInk();
    reportContent();
  }
}

function hasFading(): boolean {
  return shapes().some((s) => s.fadeMs > 0);
}

function startAnimation() {
  if (animating) return;
  animating = true;
  requestAnimationFrame(frame);
}

function frame() {
  const busy = hasFading() || laser.length > 0;
  if (hasFading()) {
    sweepExpired();
    redrawInk();
  }
  redrawLive();
  if (busy) requestAnimationFrame(frame);
  else animating = false;
}

// ------------------------------------------------------------------ live layer

interface Draft {
  tool: Tool;
  x0: number;
  y0: number;
  x: number;
  y: number;
  pts: number[];
  shift: boolean;
  ctrl: boolean;
}
let draft: Draft | null = null;
let dragging: { id: number; x0: number; y0: number; dx: number; dy: number; shape: Shape } | null = null;
const erasing = new Set<number>();
let eraserPos: { x: number; y: number } | null = null;
const laser: { x: number; y: number; t: number }[] = [];
const LASER_MS = 420;

function base() {
  const p = S!.pen;
  return {
    id: newId(),
    color: p.color,
    width: p.width,
    dashed: p.dashed,
    createdAt: Date.now(),
    fadeMs: p.fadeSeconds > 0 ? p.fadeSeconds * 1000 : 0,
  };
}

/** Build the shape a draft would produce (also used for the live preview). */
function shapeFromDraft(d: Draft): Shape | null {
  const b = base();
  const p = S!.pen;
  switch (d.tool) {
    case 'pen':
    case 'highlighter':
      return { ...b, kind: d.tool, pts: d.pts.length ? d.pts : [d.x0, d.y0] };
    case 'line':
    case 'arrow':
    case 'double-arrow': {
      const [x2, y2] = d.shift ? snap45(d.x0, d.y0, d.x, d.y) : [d.x, d.y];
      if (Math.hypot(x2 - d.x0, y2 - d.y0) < 3) return null;
      return { ...b, kind: d.tool, x1: d.x0, y1: d.y0, x2, y2 };
    }
    case 'rect':
    case 'ellipse':
    case 'triangle':
    case 'diamond':
    case 'star':
    case 'hexagon':
    case 'callout': {
      const r = boxFrom(d.x0, d.y0, d.x, d.y, d.shift, d.ctrl);
      if (r.w < 3 && r.h < 3) return null;
      return { ...b, kind: d.tool, ...r, fill: p.fill, rounded: p.rounded, radius: p.cornerRadius };
    }
    case 'circle': {
      const r = circleFrom(d.x0, d.y0, d.x, d.y);
      if (r.w < 4) return null;
      return { ...b, kind: 'ellipse', ...r, fill: p.fill };
    }
    default:
      return null;
  }
}

function redrawLive() {
  liveCtx.setTransform(1, 0, 0, 1, 0, 0);
  liveCtx.clearRect(0, 0, live.width, live.height);
  liveCtx.setTransform(dpr, 0, 0, dpr, 0, 0);
  const now = Date.now();

  if (draft) {
    const s = shapeFromDraft(draft);
    if (s) drawShape(liveCtx, s);
    if (draft.tool === 'circle') {
      liveCtx.save();
      liveCtx.fillStyle = S!.pen.color;
      liveCtx.beginPath();
      liveCtx.arc(draft.x0, draft.y0, 3, 0, Math.PI * 2);
      liveCtx.fill();
      liveCtx.restore();
    }
  }
  if (dragging) drawShape(liveCtx, moveShape(dragging.shape, dragging.dx, dragging.dy));
  if (selectedId != null && !dragging) {
    const s = shapes().find((x) => x.id === selectedId);
    if (s) drawSelection(liveCtx, s);
  }
  if (eraserPos && S?.pen.tool === 'eraser' && !eraserCursorOk()) {
    liveCtx.save();
    liveCtx.strokeStyle = 'rgba(255,255,255,0.95)';
    liveCtx.lineWidth = 2;
    liveCtx.shadowColor = 'rgba(0,0,0,0.6)';
    liveCtx.shadowBlur = 3;
    liveCtx.beginPath();
    liveCtx.arc(eraserPos.x, eraserPos.y, eraserRadius(), 0, Math.PI * 2);
    liveCtx.stroke();
    liveCtx.restore();
  }

  // Laser pointer: a glowing dot with a short fading tail.
  while (laser.length && now - laser[0].t > LASER_MS) laser.shift();
  if (laser.length) {
    const color = S?.pen.laserColor ?? '#ff2d2d';
    liveCtx.save();
    liveCtx.lineCap = 'round';
    liveCtx.lineJoin = 'round';
    for (let i = 1; i < laser.length; i++) {
      const a = 1 - (now - laser[i].t) / LASER_MS;
      liveCtx.strokeStyle = withAlpha(color, a * 0.85);
      liveCtx.lineWidth = 3 + a * 7;
      liveCtx.beginPath();
      liveCtx.moveTo(laser[i - 1].x, laser[i - 1].y);
      liveCtx.lineTo(laser[i].x, laser[i].y);
      liveCtx.stroke();
    }
    liveCtx.restore();
  }
  if (S?.pen.tool === 'laser' && R?.drawing && laserDot) {
    const color = S.pen.laserColor;
    liveCtx.save();
    const g = liveCtx.createRadialGradient(laserDot.x, laserDot.y, 0, laserDot.x, laserDot.y, 22);
    g.addColorStop(0, withAlpha('#ffffff', 0.95));
    g.addColorStop(0.25, withAlpha(color, 0.95));
    g.addColorStop(1, withAlpha(color, 0));
    liveCtx.fillStyle = g;
    liveCtx.beginPath();
    liveCtx.arc(laserDot.x, laserDot.y, 22, 0, Math.PI * 2);
    liveCtx.fill();
    liveCtx.restore();
  }
}
let laserDot: { x: number; y: number } | null = null;

function eraserRadius() {
  return Math.max(10, (S?.pen.width ?? 4) * 3);
}

/** The eraser ring can be the system cursor (no lag) while it fits the 128 px cursor limit. */
function eraserCursorOk() {
  return eraserRadius() * 2 + 4 <= 128;
}

// ------------------------------------------------------------------ pointer input (draw mode)

function localFromEvent(e: PointerEvent | MouseEvent) {
  return { x: e.clientX, y: e.clientY };
}

live.addEventListener('pointerdown', (e) => {
  if (!S || !R?.drawing) return;
  if (e.button === 2) {
    // Right click: drop the shape being drawn.
    draft = null;
    redrawLive();
    return;
  }
  if (e.button !== 0) return;
  if (textEdit.style.display === 'block') {
    commitText();
    return;
  }
  live.setPointerCapture(e.pointerId);
  const { x, y } = localFromEvent(e);
  const tool = S.pen.tool;
  const list = shapes();

  switch (tool) {
    case 'text': {
      openTextEditor(x, y);
      return;
    }
    case 'marker': {
      const p = S.pen;
      const n = nextMarkerNumber(list, p.markerStart);
      const pal = p.palette.length ? p.palette : [p.color];
      const color = p.markerAutoColor ? pal[(((n - p.markerStart) % pal.length) + pal.length) % pal.length] : p.color;
      const s: Shape = {
        ...base(),
        color,
        kind: 'marker',
        x,
        y,
        n,
        size: p.fontSize,
        style: p.markerStyle,
        label: markerLabel(n, p.markerFormat),
      };
      commit(list, [...list, s]);
      return;
    }
    case 'stamp': {
      const s: Shape = { ...base(), kind: 'stamp', x, y, stamp: S.pen.stamp, size: S.pen.fontSize * 1.5 };
      commit(list, [...list, s]);
      return;
    }
    case 'laser':
      laser.push({ x, y, t: Date.now() });
      laserDot = { x, y };
      startAnimation();
      return;
    case 'eraser':
      erasing.clear();
      eraserPos = { x, y };
      eraseAt(x, y, x, y);
      return;
    case 'select': {
      const hit = pick(list, x, y, 8);
      selectedId = hit?.id ?? null;
      if (hit) dragging = { id: hit.id, x0: x, y0: y, dx: 0, dy: 0, shape: hit };
      redrawInk();
      redrawLive();
      return;
    }
    default:
      draft = { tool, x0: x, y0: y, x, y, pts: [x, y], shift: e.shiftKey, ctrl: e.ctrlKey };
      redrawLive();
  }
});

live.addEventListener('pointermove', (e) => {
  if (!S || !R?.drawing) return;
  const { x, y } = localFromEvent(e);
  const tool = S.pen.tool;
  if (tool === 'laser') {
    laserDot = { x, y };
    laser.push({ x, y, t: Date.now() });
    startAnimation();
    return;
  }
  if (tool === 'eraser') {
    const from = eraserPos ?? { x, y };
    eraserPos = { x, y };
    if (e.buttons & 1) eraseAt(from.x, from.y, x, y);
    if (!eraserCursorOk()) requestLive();
    return;
  }
  if (dragging) {
    dragging.dx = x - dragging.x0;
    dragging.dy = y - dragging.y0;
    requestLive();
    return;
  }
  if (!draft) return;
  draft.shift = e.shiftKey;
  draft.ctrl = e.ctrlKey;
  if (draft.tool === 'pen' || draft.tool === 'highlighter') {
    if (e.shiftKey && draft.pts.length >= 2) {
      // Shift: a straight stroke from the start point.
      draft.pts = [draft.pts[0], draft.pts[1], x, y];
    } else {
      // Every raw sample (coalesced events), lightly stabilised so hand
      // jitter disappears without the line lagging behind the pen.
      const k = 1 - 0.78 * Math.max(0, Math.min(1, S.pen.smoothing));
      const events = typeof e.getCoalescedEvents === 'function' ? e.getCoalescedEvents() : [];
      for (const ce of events.length ? events : [e]) {
        const n = draft.pts.length;
        const px = draft.pts[n - 2];
        const py = draft.pts[n - 1];
        draft.pts.push(px + (ce.clientX - px) * k, py + (ce.clientY - py) * k);
      }
    }
  }
  draft.x = x;
  draft.y = y;
  requestLive();
});

let livePending = false;
/** Redraw the live layer once per screen frame, however many events arrive. */
function requestLive() {
  if (livePending) return;
  livePending = true;
  requestAnimationFrame(() => {
    livePending = false;
    redrawLive();
  });
}

function finishPointer(e: PointerEvent) {
  if (!S) return;
  if (live.hasPointerCapture(e.pointerId)) live.releasePointerCapture(e.pointerId);
  const list = shapes();
  if (S.pen.tool === 'eraser' && erasing.size) {
    const after = list.filter((s) => !erasing.has(s.id));
    erasing.clear();
    commit(list, after);
    return;
  }
  if (dragging) {
    const d = dragging;
    dragging = null;
    if (Math.hypot(d.dx, d.dy) > 1) {
      const after = list.map((s) => (s.id === d.id ? moveShape(s, d.dx, d.dy) : s));
      commit(list, after);
    } else {
      redrawInk();
    }
    redrawLive();
    return;
  }
  if (!draft) return;
  const d = draft;
  draft = null;
  if (d.tool === 'pen' || d.tool === 'highlighter') {
    // End exactly where the pen was lifted, then drop redundant points.
    if (d.pts.length >= 2 && !(e.shiftKey && d.pts.length === 4)) d.pts.push(e.clientX, e.clientY);
    d.pts = simplify(d.pts, 0.9);
  }
  const s = shapeFromDraft(d);
  if (s) commit(list, [...list, s]);
  redrawLive();
}
live.addEventListener('pointerup', finishPointer);
live.addEventListener('pointercancel', finishPointer);
live.addEventListener('pointerleave', () => {
  eraserPos = null;
  laserDot = null;
  redrawLive();
});
live.addEventListener('contextmenu', (e) => e.preventDefault());

live.addEventListener('dblclick', (e) => {
  if (!S || S.pen.tool !== 'select') return;
  const hit = pick(shapes(), e.clientX, e.clientY, 6);
  if (hit && hit.kind === 'text') {
    openTextEditor(hit.x, hit.y, hit);
  }
});

/** Erase everything the eraser touches on its way from (x0, y0) to (x1, y1). */
function eraseAt(x0: number, y0: number, x1: number, y1: number) {
  const r = eraserRadius();
  const steps = Math.max(1, Math.ceil(Math.hypot(x1 - x0, y1 - y0) / (r * 0.5)));
  let changed = false;
  for (const s of shapes()) {
    if (erasing.has(s.id)) continue;
    for (let i = 0; i <= steps; i++) {
      const k = i / steps;
      if (hitTest(s, x0 + (x1 - x0) * k, y0 + (y1 - y0) * k, r)) {
        erasing.add(s.id);
        changed = true;
        break;
      }
    }
  }
  if (changed) requestInk();
}

let inkPending = false;
/** Redraw the drawings once per screen frame, however many changes arrive. */
function requestInk() {
  if (inkPending) return;
  inkPending = true;
  requestAnimationFrame(() => {
    inkPending = false;
    redrawInk();
  });
}

// ------------------------------------------------------------------ text tool

let editing: { x: number; y: number; replacing: Shape | null } | null = null;

function openTextEditor(x: number, y: number, existing: Shape | null = null) {
  if (!S) return;
  const size = existing && existing.kind === 'text' ? existing.size : S.pen.fontSize;
  const color = existing ? existing.color : S.pen.color;
  editing = { x, y, replacing: existing };
  textEdit.value = existing && existing.kind === 'text' ? existing.text : '';
  textEdit.style.display = 'block';
  textEdit.style.left = `${x}px`;
  textEdit.style.top = `${y}px`;
  textEdit.style.font = textFont(size);
  textEdit.style.color = color;
  textEdit.style.caretColor = color;
  autoSizeText();
  if (existing) {
    selectedId = null;
    redrawInk();
  }
  requestAnimationFrame(() => textEdit.focus());
}

function autoSizeText() {
  textEdit.style.height = '0px';
  textEdit.style.width = '0px';
  textEdit.style.height = `${textEdit.scrollHeight + 4}px`;
  textEdit.style.width = `${Math.min(window.innerWidth - parseFloat(textEdit.style.left || '0') - 8, Math.max(80, textEdit.scrollWidth + 24))}px`;
}
textEdit.addEventListener('input', autoSizeText);
textEdit.addEventListener('keydown', (e) => {
  e.stopPropagation();
  if (e.key === 'Escape') {
    e.preventDefault();
    closeTextEditor();
  } else if (e.key === 'Enter' && !e.shiftKey) {
    e.preventDefault();
    commitText();
  }
});
textEdit.addEventListener('blur', () => {
  if (editing) commitText();
});

function closeTextEditor() {
  editing = null;
  textEdit.style.display = 'none';
  textEdit.value = '';
  redrawInk();
}

function commitText() {
  if (!editing || !S) return closeTextEditor();
  const text = textEdit.value.replace(/\s+$/, '');
  const { x, y, replacing } = editing;
  const list = shapes();
  editing = null;
  textEdit.style.display = 'none';
  if (!text) {
    if (replacing) commit(list, list.filter((s) => s.id !== replacing.id));
    else redrawInk();
    return;
  }
  const size = replacing && replacing.kind === 'text' ? replacing.size : S.pen.fontSize;
  const m = measureText(inkCtx, text, size);
  const shape: Shape = {
    ...(replacing ?? base()),
    kind: 'text',
    x,
    y,
    text,
    size,
    w: m.w,
    h: m.h,
  } as Shape;
  if (replacing) commit(list, list.map((s) => (s.id === replacing.id ? shape : s)));
  else commit(list, [...list, shape]);
}

// ------------------------------------------------------------------ keyboard (draw mode)

const TOOL_KEYS: Record<string, Tool> = {
  p: 'pen',
  h: 'highlighter',
  l: 'line',
  a: 'arrow',
  d: 'double-arrow',
  r: 'rect',
  e: 'ellipse',
  c: 'circle',
  g: 'triangle',
  t: 'text',
  n: 'marker',
  s: 'stamp',
  k: 'laser',
  x: 'eraser',
  v: 'select',
};

window.addEventListener('keydown', (e) => {
  if (!S || !R?.drawing) return;
  if (editing) return;
  const k = e.key.toLowerCase();
  if (e.key === 'Escape') {
    e.preventDefault();
    if (draft) {
      draft = null;
      redrawLive();
    } else if (selectedId != null) {
      selectedId = null;
      redrawLive();
    } else {
      void api.action('mouse');
    }
    return;
  }
  if ((e.ctrlKey || e.metaKey) && k === 'z') {
    e.preventDefault();
    void api.action(e.shiftKey ? 'redo' : 'undo');
    return;
  }
  if ((e.ctrlKey || e.metaKey) && k === 'y') {
    e.preventDefault();
    void api.action('redo');
    return;
  }
  if ((e.key === 'Delete' || e.key === 'Backspace') && selectedId != null) {
    e.preventDefault();
    const list = shapes();
    const id = selectedId;
    selectedId = null;
    commit(list, list.filter((s) => s.id !== id));
    redrawLive();
    return;
  }
  if (e.ctrlKey || e.altKey || e.metaKey) return;
  if (TOOL_KEYS[k]) {
    void api.patch({ pen: { tool: TOOL_KEYS[k] } });
    return;
  }
  if (/^[1-9]$/.test(e.key)) {
    const c = S.pen.palette[Number(e.key) - 1];
    if (c) void api.patch({ pen: { color: c } });
    return;
  }
  if (e.key === '[' || e.key === '-') void api.patch({ pen: { width: Math.max(1, S.pen.width - 1) } });
  if (e.key === ']' || e.key === '=' || e.key === '+') void api.patch({ pen: { width: S.pen.width + 1 } });
  if (k === 'w') void api.action('whiteboard');
  if (k === 'b') void api.action('blackboard');
  if (k === 'f') void api.action('freeze');
  if (e.key === 'PageDown' || e.key === 'ArrowRight') {
    if (R.board !== 'none') void api.action('pageNext');
  }
  if (e.key === 'PageUp' || e.key === 'ArrowLeft') {
    if (R.board !== 'none') void api.action('pagePrev');
  }
});

// ------------------------------------------------------------------ pointer effects

let cursorFrame = 0;
let haloSize = 0;

/** The pointer moved (screen pixels). Effects follow once per screen frame. */
function applyCursor(px: number, py: number) {
  const p = toLocal(px, py);
  cursor = p;
  if (!S) return;
  if (S.extras.trail && p.inside) {
    trailFx.move(p.x, p.y, performance.now());
    startTrail();
  } else {
    trailFx.leave();
  }
  if (!cursorFrame) cursorFrame = requestAnimationFrame(placeEffects);
}

/** Move the halo, spotlight and crosshair, snapped to whole screen pixels so thin lines stay crisp. */
function placeEffects() {
  cursorFrame = 0;
  if (!S) return;
  const p = cursor;
  const x = Math.round(p.x * dpr) / dpr;
  const y = Math.round(p.y * dpr) / dpr;
  const h = S.highlight;
  const showHalo = h.enabled && p.inside;
  halo.style.display = showHalo ? 'block' : 'none';
  if (showHalo) halo.style.transform = `translate3d(${x - haloSize / 2}px, ${y - haloSize / 2}px, 0)`;

  const sp = S.spotlight;
  const showSpot = sp.enabled && p.inside;
  spot.style.display = showSpot ? 'block' : 'none';
  if (showSpot) spot.style.transform = `translate3d(${x - sp.radius}px, ${y - sp.radius}px, 0)`;

  const ch = S.extras.crosshair && p.inside;
  crossH.style.display = ch ? 'block' : 'none';
  crossV.style.display = ch ? 'block' : 'none';
  if (ch) {
    crossH.style.transform = `translate3d(0, ${y}px, 0)`;
    crossV.style.transform = `translate3d(${x}px, 0, 0)`;
  }
  keysEl.style.visibility = p.inside ? 'visible' : 'hidden';
}

let trailRunning = false;
function startTrail() {
  if (trailRunning) return;
  trailRunning = true;
  requestAnimationFrame(trailFrame);
}
function trailFrame() {
  if (trailFx.step(performance.now())) requestAnimationFrame(trailFrame);
  else trailRunning = false;
}

const TARGET_SVG = (c: string, w: number) =>
  `<svg viewBox="0 0 100 100" width="100%" height="100%" fill="none" stroke="${c}" stroke-width="${w}" stroke-linecap="round">` +
  `<line x1="50" y1="2" x2="50" y2="24"/><line x1="50" y1="76" x2="50" y2="98"/>` +
  `<line x1="2" y1="50" x2="24" y2="50"/><line x1="76" y1="50" x2="98" y2="50"/>` +
  `<circle cx="50" cy="50" r="4" fill="${c}" stroke="none"/></svg>`;

function styleEffects() {
  if (!S) return;
  const h = S.highlight;
  const shape = h.shape;
  haloSize = shape === 'dot' ? Math.max(10, h.size * 0.3) : h.size;
  halo.className = `shape-${shape}`;
  halo.style.width = `${haloSize}px`;
  halo.style.height = `${haloSize}px`;
  halo.style.setProperty('--c', h.color);
  halo.style.setProperty('--rw', `${h.ringWidth}px`);
  const ringLike = shape === 'ring' || shape === 'pulse' || shape === 'target';
  halo.style.background =
    shape === 'glow'
      ? `radial-gradient(circle, ${withAlpha(h.color, h.opacity)} 0%, ${withAlpha(h.color, h.opacity * 0.45)} 38%, transparent 70%)`
      : ringLike
        ? 'transparent'
        : withAlpha(h.color, shape === 'dot' ? Math.max(0.8, h.opacity) : h.opacity);
  halo.style.borderWidth = shape === 'glow' ? '0' : shape === 'dot' ? '2px' : `${h.ringWidth}px`;
  halo.style.borderColor = ringLike ? h.color : shape === 'dot' ? '#ffffff' : withAlpha(h.color, Math.min(1, h.opacity + 0.35));
  halo.style.boxShadow = ringLike ? `0 0 12px ${withAlpha(h.color, 0.6)}` : shape === 'dot' ? '0 0 6px rgba(0,0,0,0.45)' : 'none';
  halo.innerHTML = shape === 'target' ? TARGET_SVG(h.color, Math.max(3, (h.ringWidth / Math.max(16, h.size)) * 100)) : '';

  const ex = S.extras;
  trailFx.setOptions({ style: ex.trailStyle, color: ex.trailColor, size: ex.trailSize, length: ex.trailLength, idle: ex.trailIdle });

  const sp = S.spotlight;
  spot.style.width = `${sp.radius * 2}px`;
  spot.style.height = `${sp.radius * 2}px`;
  spot.style.borderRadius = sp.shape === 'circle' ? '50%' : '18px';
  const dim = withAlpha(sp.color, sp.dim);
  spot.style.boxShadow = sp.soft
    ? `0 0 0 300vmax ${dim}, inset 0 0 ${sp.radius * 0.35}px ${sp.radius * 0.12}px ${dim}`
    : `0 0 0 300vmax ${dim}`;

  crossH.style.background = S.extras.crosshairColor;
  crossV.style.background = S.extras.crosshairColor;
  // Whole screen pixels only: a 2.5-pixel line (2 px at 125 % scaling) looks blurry and shimmers as it moves.
  const line = Math.max(2, Math.round(2 * dpr)) / dpr;
  crossH.style.height = `${line}px`;
  crossH.style.marginTop = `${-Math.floor(line * dpr / 2) / dpr}px`;
  crossV.style.width = `${line}px`;
  crossV.style.marginLeft = `${-Math.floor(line * dpr / 2) / dpr}px`;

  const k = S.keystrokes;
  keysEl.className = `pos-${k.position} style-${k.style}`;
  keysEl.style.fontSize = `${k.size}px`;

  clockEl.className = `corner ${S.extras.clockPosition}`;
  timerEl.className = `corner ${S.timer.position}`;
  timerEl.style.fontSize = `${S.timer.size}px`;

  // Effects off: hide right away (no mouse event needed).
  if (!h.enabled) halo.style.display = 'none';
  if (!sp.enabled) spot.style.display = 'none';
  if (!S.extras.crosshair) {
    crossH.style.display = 'none';
    crossV.style.display = 'none';
  }
  if (!S.extras.trail) trailFx.clear();
  if (!k.enabled) keysEl.innerHTML = '';
  applyCursor(cursor.x * dpr + origin.x, cursor.y * dpr + origin.y);
  updateClock();
  styleCursor();
}

function clickRing(px: number, py: number, button: number) {
  if (!S || !S.highlight.enabled || !S.highlight.clicks) return;
  const p = toLocal(px, py);
  if (!p.inside) return;
  const h = S.highlight;
  const color = button === 1 ? h.rightColor : button === 2 ? h.middleColor : h.leftColor;
  const el = document.createElement('div');
  el.className = 'ring';
  const size = Math.max(40, h.size * 0.9);
  el.style.width = `${size}px`;
  el.style.height = `${size}px`;
  el.style.left = `${p.x - size / 2}px`;
  el.style.top = `${p.y - size / 2}px`;
  el.style.borderColor = color;
  el.style.boxShadow = `0 0 10px ${withAlpha(color, 0.7)}`;
  el.addEventListener('animationend', () => el.remove());
  clicks.appendChild(el);
  while (clicks.children.length > 12) clicks.firstChild?.remove();
}

// ------------------------------------------------------------------ keystrokes

interface Chip {
  el: HTMLElement;
  kind: KeyOut['kind'];
  text: string;
  timer: number;
}
const chips: Chip[] = [];

function showKey(k: KeyOut) {
  if (!S?.keystrokes.enabled || !cursor.inside) return;
  const dur = S.keystrokes.durationMs;
  const last = chips[chips.length - 1];
  if (k.kind === 'text' && last && last.kind === 'text' && last.el.isConnected) {
    last.text = (last.text + k.label).slice(-48);
    last.el.textContent = last.text;
    window.clearTimeout(last.timer);
    last.timer = window.setTimeout(() => dropChip(last), dur);
    return;
  }
  const el = document.createElement('div');
  el.className = `chip ${k.kind}`;
  el.textContent = k.label;
  const chip: Chip = { el, kind: k.kind, text: k.label, timer: 0 };
  chip.timer = window.setTimeout(() => dropChip(chip), dur);
  chips.push(chip);
  keysEl.appendChild(el);
  while (chips.length > 4) dropChip(chips[0], true);
}

function dropChip(c: Chip, now = false) {
  const i = chips.indexOf(c);
  if (i >= 0) chips.splice(i, 1);
  window.clearTimeout(c.timer);
  if (now) c.el.remove();
  else {
    c.el.classList.add('out');
    window.setTimeout(() => c.el.remove(), 260);
  }
}

// ------------------------------------------------------------------ clock & timer

let clockTimer = 0;
function updateClock() {
  const show = !!S?.extras.clock;
  clockEl.style.display = show ? 'block' : 'none';
  if (show) {
    const d = new Date();
    clockEl.textContent = d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
  }
}

function fmt(ms: number): string {
  const total = Math.max(0, Math.round(ms / 1000));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  const mm = String(m).padStart(2, '0');
  const ss = String(s).padStart(2, '0');
  return h > 0 ? `${h}:${mm}:${ss}` : `${mm}:${ss}`;
}

let beeped = false;
function updateTimer() {
  const t = R?.timer;
  if (!t?.active) {
    timerEl.style.display = 'none';
    beeped = false;
    return;
  }
  timerEl.style.display = 'flex';
  const now = Date.now();
  const labelEl = timerEl.querySelector('.t-label') as HTMLElement;
  const valueEl = timerEl.querySelector('.t-value') as HTMLElement;
  const bar = timerEl.querySelector('.t-bar i') as HTMLElement;
  if (t.mode === 'countdown') {
    const left = t.paused ? t.pausedValue : t.endAt - now;
    valueEl.textContent = fmt(Math.max(0, left));
    labelEl.textContent = t.paused ? 'Paused' : left <= 0 ? "Time's up" : 'Time left';
    bar.style.width = `${Math.max(0, Math.min(100, (left / Math.max(1, t.totalMs)) * 100))}%`;
    timerEl.classList.toggle('done', left <= 0);
    timerEl.classList.toggle('warn', left > 0 && left <= 60_000);
    if (left <= 0 && !beeped) {
      beeped = true;
      if (isPrimary && S?.timer.sound) beep();
    }
    if (left > 0) beeped = false;
  } else {
    const el = t.paused ? t.pausedValue : now - t.startedAt;
    valueEl.textContent = fmt(el);
    labelEl.textContent = t.paused ? 'Paused' : 'Stopwatch';
    bar.style.width = '0%';
    timerEl.classList.remove('done', 'warn');
  }
}

function beep() {
  try {
    const ac = new AudioContext();
    const t0 = ac.currentTime;
    [0, 0.28, 0.56].forEach((d) => {
      const o = ac.createOscillator();
      const g = ac.createGain();
      o.type = 'sine';
      o.frequency.value = 880;
      g.gain.setValueAtTime(0.0001, t0 + d);
      g.gain.exponentialRampToValueAtTime(0.25, t0 + d + 0.02);
      g.gain.exponentialRampToValueAtTime(0.0001, t0 + d + 0.22);
      o.connect(g).connect(ac.destination);
      o.start(t0 + d);
      o.stop(t0 + d + 0.25);
    });
    window.setTimeout(() => void ac.close(), 1200);
  } catch {
    /* no audio device */
  }
}

function tick() {
  updateClock();
  updateTimer();
}

function scheduleTick() {
  const need = !!S?.extras.clock || !!R?.timer.active;
  if (need && !clockTimer) clockTimer = window.setInterval(tick, 250);
  if (!need && clockTimer) {
    window.clearInterval(clockTimer);
    clockTimer = 0;
  }
  tick();
}

// ------------------------------------------------------------------ board, mode, cursor

function boardPattern(kind: 'white' | 'black', pattern: string): string {
  const line = kind === 'white' ? 'rgba(40,60,120,0.13)' : 'rgba(255,255,255,0.10)';
  switch (pattern) {
    case 'grid':
      return `linear-gradient(${line} 1px, transparent 1px) 0 0 / 40px 40px, linear-gradient(90deg, ${line} 1px, transparent 1px) 0 0 / 40px 40px`;
    case 'lines':
      return `linear-gradient(transparent 39px, ${line} 39px, ${line} 40px) 0 0 / 100% 40px`;
    case 'dots':
      return `radial-gradient(${line.replace(/0\.1\d?\)/, '0.35)')} 1.4px, transparent 1.6px) 0 0 / 28px 28px`;
    default:
      return 'none';
  }
}

function applyRuntime() {
  if (!R || !S) return;
  document.body.classList.toggle('drawing', R.drawing);
  if (R.board !== 'none') {
    const kind = R.board;
    boardEl.style.display = 'block';
    boardEl.style.backgroundColor = kind === 'white' ? S.board.whiteColor : S.board.blackColor;
    boardEl.style.background = `${boardPattern(kind, S.board.pattern)}`;
    boardEl.style.backgroundColor = kind === 'white' ? S.board.whiteColor : S.board.blackColor;
    pageEl.style.display = 'block';
    pageEl.className = kind;
    pageEl.textContent = `Page ${R.page + 1} / ${R.pages}`;
  } else {
    boardEl.style.display = 'none';
    pageEl.style.display = 'none';
  }
  frozenEl.style.display = R.frozen && frozenEl.src ? 'block' : 'none';
  if (!R.drawing) {
    if (editing) commitText();
    draft = null;
    dragging = null;
    selectedId = null;
    laser.length = 0;
    laserDot = null;
    eraserPos = null;
  }
  redrawInk();
  redrawLive();
  scheduleTick();
  styleCursor();
}

let lastDrawing = false;
let badgeTimer = 0;
function showBadge() {
  if (!R) return;
  if (R.drawing && !lastDrawing && cursor.inside) {
    badge.textContent = 'Drawing mode — press Esc to use the mouse again';
    badge.classList.add('show');
    window.clearTimeout(badgeTimer);
    badgeTimer = window.setTimeout(() => badge.classList.remove('show'), 2600);
  }
  if (!R.drawing) badge.classList.remove('show');
  lastDrawing = R.drawing;
}

function svgCursor(svg: string, hx: number, hy: number, fallback: string) {
  return `url("data:image/svg+xml;utf8,${encodeURIComponent(svg)}") ${hx} ${hy}, ${fallback}`;
}

function styleCursor() {
  if (!S || !R?.drawing) {
    live.style.cursor = 'default';
    return;
  }
  const p = S.pen;
  const c = p.color;
  switch (p.tool) {
    case 'pen':
    case 'highlighter': {
      const d = Math.max(6, Math.min(48, p.tool === 'highlighter' ? Math.max(14, p.width * 4) : p.width + 4));
      const r = d / 2;
      const size = Math.ceil(d + 4);
      const svg = `<svg xmlns='http://www.w3.org/2000/svg' width='${size}' height='${size}'><circle cx='${size / 2}' cy='${size / 2}' r='${r}' fill='${withAlpha(c, p.tool === 'highlighter' ? 0.4 : 0.9)}' stroke='white' stroke-width='1.5'/></svg>`;
      live.style.cursor = svgCursor(svg, size / 2, size / 2, 'crosshair');
      break;
    }
    case 'text':
      live.style.cursor = 'text';
      break;
    case 'eraser': {
      if (!eraserCursorOk()) {
        live.style.cursor = 'none';
        break;
      }
      const r = eraserRadius();
      const size = Math.ceil(r * 2 + 4);
      const svg = `<svg xmlns='http://www.w3.org/2000/svg' width='${size}' height='${size}'><circle cx='${size / 2}' cy='${size / 2}' r='${r}' fill='rgba(255,255,255,0.12)' stroke='black' stroke-opacity='0.55' stroke-width='3'/><circle cx='${size / 2}' cy='${size / 2}' r='${r}' fill='none' stroke='white' stroke-width='1.5'/></svg>`;
      live.style.cursor = svgCursor(svg, size / 2, size / 2, 'crosshair');
      break;
    }
    case 'laser':
      live.style.cursor = 'none';
      break;
    case 'select':
      live.style.cursor = 'default';
      break;
    default:
      live.style.cursor = 'crosshair';
  }
}

// ------------------------------------------------------------------ events from Rust

void on<[number, number]>('lp://cursor', ([x, y]) => applyCursor(x, y));
void on<{ x: number; y: number; button: number }>('lp://click', (c) => clickRing(c.x, c.y, c.button));
void on<KeyOut>('lp://key', showKey);
void on<Settings>('lp://settings', (s) => {
  // The selection box belongs to the Select tool; drop it when another tool is picked.
  if (s.pen.tool !== 'select' && selectedId != null) {
    selectedId = null;
    requestLive();
  }
  S = s;
  styleEffects();
  applyRuntime();
});
void on<Runtime>('lp://runtime', (r) => {
  const layerChanged = !R || R.board !== r.board || R.page !== r.page;
  R = r;
  if (layerChanged) selectedId = null;
  applyRuntime();
  showBadge();
});
void on<{ target: string | null; cmd: string }>('lp://cmd', ({ target, cmd }) => {
  if (target && target !== label) return;
  if (cmd === 'clear') clearLayer();
  else if (cmd === 'undo') undo();
  else if (cmd === 'redo') redo();
});
void on<{ target: string | null; url: string | null }>('lp://freeze', ({ target, url }) => {
  if (target && target !== label) return;
  if (url) frozenEl.src = url;
  else frozenEl.removeAttribute('src');
  frozenEl.style.display = url && R?.frozen !== false ? 'block' : 'none';
});
void on<{ hide: 'none' | 'effects' | 'all' }>('lp://snap', ({ hide }) => {
  document.body.classList.toggle('snap-effects', hide === 'effects');
  document.body.classList.toggle('snap-all', hide === 'all');
});

// ------------------------------------------------------------------ start

async function start(attempt = 0) {
  try {
    await measure();
    // A request sent while the app is still starting can fail or never return: try again.
    const [s, r] = await Promise.race([
      Promise.all([api.getSettings(), api.getRuntime()]),
      new Promise<never>((_, fail) => window.setTimeout(() => fail(new Error('no answer')), 2000)),
    ]);
    if (!S) S = s;
    if (!R) R = r;
    styleEffects();
    applyRuntime();
    const [cx, cy] = await api.cursorPos();
    applyCursor(cx, cy);
  } catch {
    if (attempt < 60) window.setTimeout(() => void start(attempt + 1), 300);
  }
}
void start();
