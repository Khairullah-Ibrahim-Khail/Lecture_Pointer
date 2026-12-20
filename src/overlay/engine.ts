// Pure drawing engine: shape model, geometry helpers, hit testing and
// rendering onto a 2D canvas. No DOM or Tauri access here, so it is tested
// directly (tests/engine.test.ts).

import type { Fill, MarkerFormat, MarkerStyle, StampKind } from '../shared/types';

interface Base {
  id: number;
  color: string;
  width: number;
  dashed: boolean;
  createdAt: number;
  /** 0 = permanent; otherwise the shape fades out and disappears. */
  fadeMs: number;
}

type StrokeShape = Base & { kind: 'pen' | 'highlighter'; pts: number[] };
type LineShape = Base & { kind: 'line' | 'arrow' | 'double-arrow'; x1: number; y1: number; x2: number; y2: number };
export type BoxKind = 'rect' | 'ellipse' | 'triangle' | 'diamond' | 'star' | 'hexagon' | 'callout';
type BoxShape = Base & {
  kind: BoxKind;
  x: number;
  y: number;
  w: number;
  h: number;
  fill: Fill;
  rounded?: boolean;
  /** Corner size in px when rounded; older shapes without it use an automatic size. */
  radius?: number;
};
type TextShape = Base & { kind: 'text'; x: number; y: number; text: string; size: number; w: number; h: number };
type MarkerShape = Base & {
  kind: 'marker';
  x: number;
  y: number;
  n: number;
  size: number;
  /** Older markers have neither: a circle showing the plain number. */
  style?: MarkerStyle;
  label?: string;
};
export type StampShape = Base & { kind: 'stamp'; x: number; y: number; stamp: StampKind; size: number };

export type Shape = StrokeShape | LineShape | BoxShape | TextShape | MarkerShape | StampShape;

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

let nextId = 1;
export function newId(): number {
  return nextId++;
}

// ------------------------------------------------------------------ colour

function hexToRgb(hex: string): [number, number, number] {
  let h = hex.replace('#', '');
  if (h.length === 3) h = h.split('').map((c) => c + c).join('');
  const v = parseInt(h.slice(0, 6), 16);
  if (Number.isNaN(v)) return [255, 69, 58];
  return [(v >> 16) & 255, (v >> 8) & 255, v & 255];
}

export function withAlpha(hex: string, a: number): string {
  const [r, g, b] = hexToRgb(hex);
  return `rgba(${r},${g},${b},${Math.max(0, Math.min(1, a))})`;
}

/** Black or white, whichever reads better on top of `hex`. */
export function contrast(hex: string): string {
  const [r, g, b] = hexToRgb(hex);
  const lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255;
  return lum > 0.6 ? '#111111' : '#ffffff';
}

// ------------------------------------------------------------------ geometry

/** Box from two corners. `square` keeps width = height, `fromCenter` grows both ways. */
export function boxFrom(x0: number, y0: number, x1: number, y1: number, square = false, fromCenter = false): Rect {
  let dx = x1 - x0;
  let dy = y1 - y0;
  if (square) {
    const m = Math.max(Math.abs(dx), Math.abs(dy));
    dx = Math.sign(dx || 1) * m;
    dy = Math.sign(dy || 1) * m;
  }
  if (fromCenter) {
    return { x: x0 - Math.abs(dx), y: y0 - Math.abs(dy), w: Math.abs(dx) * 2, h: Math.abs(dy) * 2 };
  }
  return { x: Math.min(x0, x0 + dx), y: Math.min(y0, y0 + dy), w: Math.abs(dx), h: Math.abs(dy) };
}

/** Circle drawn from its centre to a point on the edge. */
export function circleFrom(cx: number, cy: number, x: number, y: number): Rect {
  const r = Math.hypot(x - cx, y - cy);
  return { x: cx - r, y: cy - r, w: r * 2, h: r * 2 };
}

/** Snap the end point so the line is at a multiple of 45 degrees. */
export function snap45(x0: number, y0: number, x1: number, y1: number): [number, number] {
  const dx = x1 - x0;
  const dy = y1 - y0;
  const len = Math.hypot(dx, dy);
  const step = Math.PI / 4;
  const a = Math.round(Math.atan2(dy, dx) / step) * step;
  return [x0 + Math.cos(a) * len, y0 + Math.sin(a) * len];
}

export function distToSegment(px: number, py: number, x1: number, y1: number, x2: number, y2: number): number {
  const dx = x2 - x1;
  const dy = y2 - y1;
  const len2 = dx * dx + dy * dy;
  let t = len2 === 0 ? 0 : ((px - x1) * dx + (py - y1) * dy) / len2;
  t = Math.max(0, Math.min(1, t));
  return Math.hypot(px - (x1 + t * dx), py - (y1 + t * dy));
}

/** Drop points closer than `tol` to the previous kept point. */
export function simplify(pts: number[], tol = 1.2): number[] {
  if (pts.length <= 4) return pts.slice();
  const out = [pts[0], pts[1]];
  for (let i = 2; i < pts.length - 2; i += 2) {
    const lx = out[out.length - 2];
    const ly = out[out.length - 1];
    if (Math.hypot(pts[i] - lx, pts[i + 1] - ly) >= tol) out.push(pts[i], pts[i + 1]);
  }
  out.push(pts[pts.length - 2], pts[pts.length - 1]);
  return out;
}

function triangleCorners(b: Rect): number[] {
  return [b.x + b.w / 2, b.y, b.x + b.w, b.y + b.h, b.x, b.y + b.h];
}

/** Corner points of every polygon-based box shape (not the ellipse). */
export function polygonPoints(kind: BoxKind, b: Rect): number[] {
  const { x, y, w, h } = b;
  const cx = x + w / 2;
  const cy = y + h / 2;
  switch (kind) {
    case 'rect':
      return [x, y, x + w, y, x + w, y + h, x, y + h];
    case 'triangle':
      return triangleCorners(b);
    case 'diamond':
      return [cx, y, x + w, cy, cx, y + h, x, cy];
    case 'hexagon':
      return [x + w * 0.25, y, x + w * 0.75, y, x + w, cy, x + w * 0.75, y + h, x + w * 0.25, y + h, x, cy];
    case 'star': {
      const pts: number[] = [];
      for (let i = 0; i < 10; i++) {
        const k = i % 2 === 0 ? 1 : 0.42;
        const a = -Math.PI / 2 + (i * Math.PI) / 5;
        pts.push(cx + (Math.cos(a) * w * k) / 2, cy + (Math.sin(a) * h * k) / 2 + h * 0.05);
      }
      return pts;
    }
    case 'callout': {
      const bh = h * 0.78;
      return [x, y, x + w, y, x + w, y + bh, x + w * 0.42, y + bh, x + w * 0.18, y + h, x + w * 0.24, y + bh, x, y + bh];
    }
    case 'ellipse':
      return [x, y, x + w, y, x + w, y + h, x, y + h];
  }
}

/** Corner radius used when "rounded corners" is on; never more than half the short side. */
export function cornerRadius(b: Rect, radius?: number): number {
  const half = Math.min(b.w, b.h) / 2;
  if (radius === undefined || !Number.isFinite(radius)) return Math.max(4, Math.min(28, Math.min(b.w, b.h) * 0.18));
  return Math.max(0, Math.min(radius, half));
}

/**
 * Radius for every corner of a polygon. Each corner gets at most `cap` of its
 * shorter neighbouring edge, so short edges (star points) stay pointed and
 * never melt into a blob; a speech bubble's tail tip stays sharp.
 */
export function vertexRadii(kind: BoxKind, pts: number[], r: number): number[] {
  const n = pts.length / 2;
  const out: number[] = [];
  for (let i = 0; i < n; i++) {
    const px = pts[i * 2];
    const py = pts[i * 2 + 1];
    const nx = pts[((i + 1) % n) * 2];
    const ny = pts[((i + 1) % n) * 2 + 1];
    const qx = pts[((i - 1 + n) % n) * 2];
    const qy = pts[((i - 1 + n) % n) * 2 + 1];
    const edge = Math.min(Math.hypot(px - qx, py - qy), Math.hypot(nx - px, ny - py));
    let want = r;
    let cap = 0.5;
    if (kind === 'star') {
      want = r * 0.5;
      cap = 0.2;
    } else if (kind === 'callout' && i >= 3 && i <= 5) {
      // Tail: sharp tip (4), gently rounded joins with the bubble (3, 5).
      want = i === 4 ? 0 : r * 0.5;
      cap = 0.3;
    }
    out.push(Math.max(0, Math.min(want, edge * cap)));
  }
  return out;
}

/** Closed polygon path; corners with a radius above 0 are rounded. */
function polyPath(ctx: CanvasRenderingContext2D, pts: number[], radii: number[] | null) {
  const n = pts.length / 2;
  ctx.beginPath();
  if (!radii || n < 3) {
    ctx.moveTo(pts[0], pts[1]);
    for (let i = 1; i < n; i++) ctx.lineTo(pts[i * 2], pts[i * 2 + 1]);
    ctx.closePath();
    return;
  }
  // Start halfway along the last edge, then round each corner with arcTo.
  const lx = pts[(n - 1) * 2];
  const ly = pts[(n - 1) * 2 + 1];
  ctx.moveTo((lx + pts[0]) / 2, (ly + pts[1]) / 2);
  for (let i = 0; i < n; i++) {
    const nx = pts[((i + 1) % n) * 2];
    const ny = pts[((i + 1) % n) * 2 + 1];
    if (radii[i] > 0) ctx.arcTo(pts[i * 2], pts[i * 2 + 1], nx, ny, radii[i]);
    else ctx.lineTo(pts[i * 2], pts[i * 2 + 1]);
  }
  ctx.closePath();
}

function markerRadius(size: number): number {
  return Math.max(12, size * 0.62);
}

/** Where a marker's round head sits (a pin's head is above its tip). */
function markerHead(s: MarkerShape): { x: number; y: number; r: number } {
  const r = markerRadius(s.size);
  return s.style === 'pin' ? { x: s.x, y: s.y - r * 1.55, r } : { x: s.x, y: s.y, r };
}

/** Half the width of a marker's body (badges grow with longer labels). */
function markerHalfWidth(s: MarkerShape): number {
  const r = markerRadius(s.size);
  const len = (s.label ?? String(s.n)).length;
  return s.style === 'badge' ? r * Math.max(1, 0.55 + len * 0.42) : r;
}

const ROMAN: [number, string][] = [
  [1000, 'm'], [900, 'cm'], [500, 'd'], [400, 'cd'], [100, 'c'], [90, 'xc'],
  [50, 'l'], [40, 'xl'], [10, 'x'], [9, 'ix'], [5, 'v'], [4, 'iv'], [1, 'i'],
];

/** The text a marker shows for number `n`: 1 2 3, A B C, a b c or i ii iii. */
export function markerLabel(n: number, format: MarkerFormat): string {
  n = Math.max(1, Math.floor(n));
  if (format === 'ABC' || format === 'abc') {
    let out = '';
    let v = n;
    while (v > 0) {
      v -= 1;
      out = String.fromCharCode(65 + (v % 26)) + out;
      v = Math.floor(v / 26);
    }
    return format === 'abc' ? out.toLowerCase() : out;
  }
  if (format === 'roman') {
    let out = '';
    let v = n;
    for (const [k, r] of ROMAN) {
      while (v >= k) {
        out += r;
        v -= k;
      }
    }
    return out;
  }
  return String(n);
}

function bounds(s: Shape): Rect {
  switch (s.kind) {
    case 'pen':
    case 'highlighter': {
      let minX = Infinity;
      let minY = Infinity;
      let maxX = -Infinity;
      let maxY = -Infinity;
      for (let i = 0; i < s.pts.length; i += 2) {
        minX = Math.min(minX, s.pts[i]);
        maxX = Math.max(maxX, s.pts[i]);
        minY = Math.min(minY, s.pts[i + 1]);
        maxY = Math.max(maxY, s.pts[i + 1]);
      }
      const pad = strokeWidth(s) / 2;
      return { x: minX - pad, y: minY - pad, w: maxX - minX + pad * 2, h: maxY - minY + pad * 2 };
    }
    case 'line':
    case 'arrow':
    case 'double-arrow': {
      const pad = Math.max(s.width, headSize(s.width));
      return {
        x: Math.min(s.x1, s.x2) - pad,
        y: Math.min(s.y1, s.y2) - pad,
        w: Math.abs(s.x2 - s.x1) + pad * 2,
        h: Math.abs(s.y2 - s.y1) + pad * 2,
      };
    }
    case 'rect':
    case 'ellipse':
    case 'triangle':
    case 'diamond':
    case 'star':
    case 'hexagon':
    case 'callout':
      return { x: s.x - s.width / 2, y: s.y - s.width / 2, w: s.w + s.width, h: s.h + s.width };
    case 'text':
      return { x: s.x, y: s.y, w: s.w, h: s.h };
    case 'marker': {
      const h = markerHead(s);
      const w = markerHalfWidth(s);
      const bottom = s.style === 'pin' ? s.y : h.y + h.r;
      return { x: h.x - w, y: h.y - h.r, w: w * 2, h: bottom - (h.y - h.r) };
    }
    case 'stamp':
      return { x: s.x - s.size / 2, y: s.y - s.size / 2, w: s.size, h: s.size };
  }
}

function strokeWidth(s: Shape): number {
  return s.kind === 'highlighter' ? Math.max(14, s.width * 4) : s.width;
}

function headSize(width: number): number {
  return Math.max(12, width * 3.4);
}

function inside(r: Rect, x: number, y: number, pad = 0): boolean {
  return x >= r.x - pad && x <= r.x + r.w + pad && y >= r.y - pad && y <= r.y + r.h + pad;
}

function nearPolyline(pts: number[], x: number, y: number, tol: number, closed = false): boolean {
  if (pts.length === 2) return Math.hypot(x - pts[0], y - pts[1]) <= tol;
  const n = pts.length;
  for (let i = 0; i + 3 < n; i += 2) {
    if (distToSegment(x, y, pts[i], pts[i + 1], pts[i + 2], pts[i + 3]) <= tol) return true;
  }
  if (closed && n >= 6 && distToSegment(x, y, pts[n - 2], pts[n - 1], pts[0], pts[1]) <= tol) return true;
  return false;
}

function pointInPolygon(pts: number[], x: number, y: number): boolean {
  let c = false;
  for (let i = 0, j = pts.length - 2; i < pts.length; j = i, i += 2) {
    const xi = pts[i];
    const yi = pts[i + 1];
    const xj = pts[j];
    const yj = pts[j + 1];
    if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) c = !c;
  }
  return c;
}

/** Does the point (x, y) touch the shape? `tol` is extra slack in pixels. */
export function hitTest(s: Shape, x: number, y: number, tol = 6): boolean {
  switch (s.kind) {
    case 'pen':
    case 'highlighter':
      return nearPolyline(s.pts, x, y, tol + strokeWidth(s) / 2);
    case 'line':
    case 'arrow':
    case 'double-arrow':
      return distToSegment(x, y, s.x1, s.y1, s.x2, s.y2) <= tol + s.width / 2;
    case 'rect': {
      if (s.fill !== 'none') return inside(s, x, y, tol);
      const pts = [s.x, s.y, s.x + s.w, s.y, s.x + s.w, s.y + s.h, s.x, s.y + s.h];
      return nearPolyline(pts, x, y, tol + s.width / 2, true);
    }
    case 'diamond':
    case 'star':
    case 'hexagon':
    case 'callout': {
      const pts = polygonPoints(s.kind, s);
      if (s.fill !== 'none' && pointInPolygon(pts, x, y)) return true;
      return nearPolyline(pts, x, y, tol + s.width / 2, true);
    }
    case 'ellipse': {
      const rx = s.w / 2;
      const ry = s.h / 2;
      if (rx < 1 || ry < 1) return inside(s, x, y, tol);
      const cx = s.x + rx;
      const cy = s.y + ry;
      const d = Math.hypot((x - cx) / rx, (y - cy) / ry);
      if (s.fill !== 'none') return d <= 1 + tol / Math.min(rx, ry);
      const edge = (tol + s.width / 2) / Math.min(rx, ry);
      return Math.abs(d - 1) <= edge;
    }
    case 'triangle': {
      const pts = triangleCorners(s);
      if (s.fill !== 'none' && pointInPolygon(pts, x, y)) return true;
      return nearPolyline(pts, x, y, tol + s.width / 2, true);
    }
    case 'text':
    case 'stamp':
      return inside(bounds(s), x, y, tol);
    case 'marker':
      if (s.style === 'badge' || s.style === 'square' || s.style === 'pin') return inside(bounds(s), x, y, tol);
      return Math.hypot(x - s.x, y - s.y) <= markerRadius(s.size) + tol;
  }
}

/** Topmost shape at a point, or null. */
export function pick(shapes: Shape[], x: number, y: number, tol = 6): Shape | null {
  for (let i = shapes.length - 1; i >= 0; i--) if (hitTest(shapes[i], x, y, tol)) return shapes[i];
  return null;
}

export function moveShape<T extends Shape>(s: T, dx: number, dy: number): T {
  switch (s.kind) {
    case 'pen':
    case 'highlighter':
      return { ...s, pts: s.pts.map((v, i) => v + (i % 2 === 0 ? dx : dy)) };
    case 'line':
    case 'arrow':
    case 'double-arrow':
      return { ...s, x1: s.x1 + dx, y1: s.y1 + dy, x2: s.x2 + dx, y2: s.y2 + dy };
    default:
      return { ...s, x: (s as { x: number }).x + dx, y: (s as { y: number }).y + dy } as T;
  }
}

/** Opacity of a fading shape at time `now` (1 = solid, 0 = gone). */
export function fadeAlpha(s: Shape, now: number): number {
  if (!s.fadeMs) return 1;
  const left = s.createdAt + s.fadeMs - now;
  if (left <= 0) return 0;
  const tail = Math.min(800, s.fadeMs * 0.4);
  return left >= tail ? 1 : left / tail;
}

export function isExpired(s: Shape, now: number): boolean {
  return s.fadeMs > 0 && now >= s.createdAt + s.fadeMs;
}

/** The next number: one more than the highest so far, or `start` on an empty page. */
export function nextMarkerNumber(shapes: Shape[], start = 1): number {
  let n = 0;
  for (const s of shapes) if (s.kind === 'marker') n = Math.max(n, s.n);
  return n ? n + 1 : Math.max(1, Math.floor(start));
}

// ------------------------------------------------------------------ render

function drawMarker(ctx: CanvasRenderingContext2D, s: MarkerShape) {
  const style = s.style ?? 'circle';
  const label = s.label ?? String(s.n);
  const { x, y, r } = markerHead(s);
  const edge = contrast(s.color) === '#ffffff' ? 'rgba(255,255,255,0.9)' : 'rgba(0,0,0,0.6)';
  ctx.beginPath();
  switch (style) {
    case 'square':
      ctx.roundRect(x - r, y - r, r * 2, r * 2, r * 0.32);
      break;
    case 'badge': {
      const w = markerHalfWidth(s);
      ctx.roundRect(x - w, y - r * 0.82, w * 2, r * 1.64, r * 0.82);
      break;
    }
    case 'pin': {
      // A map pin: round head, point exactly where the teacher clicked.
      const a = Math.asin(1 / 1.55);
      ctx.moveTo(s.x, s.y);
      ctx.arc(x, y, r, Math.PI / 2 + a, Math.PI / 2 - a);
      ctx.closePath();
      break;
    }
    default:
      ctx.arc(x, y, r, 0, Math.PI * 2);
  }
  const outline = style === 'outline';
  ctx.fillStyle = outline ? 'rgba(255,255,255,0.92)' : s.color;
  ctx.shadowColor = 'rgba(0,0,0,0.35)';
  ctx.shadowBlur = 6;
  ctx.fill();
  ctx.shadowBlur = 0;
  ctx.lineWidth = outline ? Math.max(3, r * 0.2) : Math.max(2, r * 0.12);
  ctx.strokeStyle = outline ? s.color : edge;
  ctx.stroke();
  ctx.fillStyle = outline ? s.color : contrast(s.color);
  const fit = style === 'badge' ? 1.05 : label.length > 2 ? 0.7 : label.length > 1 ? 0.95 : 1.15;
  ctx.font = `800 ${r * fit}px ${FONT}`;
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.fillText(label, x, y + r * 0.05, (style === 'badge' ? markerHalfWidth(s) : r) * 1.7);
}

const FONT = '"Segoe UI", "Noto Naskh Arabic", "Noto Sans", system-ui, sans-serif';

export function textFont(size: number): string {
  return `600 ${size}px ${FONT}`;
}

export function measureText(ctx: CanvasRenderingContext2D, text: string, size: number): { w: number; h: number } {
  ctx.save();
  ctx.font = textFont(size);
  const lines = text.split('\n');
  let w = 0;
  for (const l of lines) w = Math.max(w, ctx.measureText(l || ' ').width);
  ctx.restore();
  return { w: Math.ceil(w) + 4, h: Math.ceil(lines.length * size * 1.25) };
}

function smoothPath(ctx: CanvasRenderingContext2D, pts: number[]) {
  ctx.beginPath();
  ctx.moveTo(pts[0], pts[1]);
  if (pts.length === 4) {
    ctx.lineTo(pts[2], pts[3]);
    return;
  }
  for (let i = 2; i < pts.length - 2; i += 2) {
    const mx = (pts[i] + pts[i + 2]) / 2;
    const my = (pts[i + 1] + pts[i + 3]) / 2;
    ctx.quadraticCurveTo(pts[i], pts[i + 1], mx, my);
  }
  ctx.lineTo(pts[pts.length - 2], pts[pts.length - 1]);
}

function arrowHead(ctx: CanvasRenderingContext2D, x1: number, y1: number, x2: number, y2: number, width: number) {
  const size = headSize(width);
  const a = Math.atan2(y2 - y1, x2 - x1);
  const spread = Math.PI / 7;
  ctx.beginPath();
  ctx.moveTo(x2, y2);
  ctx.lineTo(x2 - size * Math.cos(a - spread), y2 - size * Math.sin(a - spread));
  ctx.lineTo(x2 - size * Math.cos(a + spread), y2 - size * Math.sin(a + spread));
  ctx.closePath();
  ctx.fill();
}

function fillStyle(s: BoxShape): string | null {
  if (s.fill === 'solid') return s.color;
  if (s.fill === 'tint') return withAlpha(s.color, 0.22);
  return null;
}

function starPath(ctx: CanvasRenderingContext2D, cx: number, cy: number, r: number) {
  ctx.beginPath();
  for (let i = 0; i < 10; i++) {
    const rad = i % 2 === 0 ? r : r * 0.45;
    const a = -Math.PI / 2 + (i * Math.PI) / 5;
    const x = cx + Math.cos(a) * rad;
    const y = cy + Math.sin(a) * rad;
    if (i === 0) ctx.moveTo(x, y);
    else ctx.lineTo(x, y);
  }
  ctx.closePath();
}

function heartPath(ctx: CanvasRenderingContext2D, cx: number, cy: number, r: number) {
  ctx.beginPath();
  ctx.moveTo(cx, cy + r * 0.85);
  ctx.bezierCurveTo(cx - r * 1.3, cy, cx - r * 0.6, cy - r * 1.05, cx, cy - r * 0.35);
  ctx.bezierCurveTo(cx + r * 0.6, cy - r * 1.05, cx + r * 1.3, cy, cx, cy + r * 0.85);
  ctx.closePath();
}

function drawStamp(ctx: CanvasRenderingContext2D, s: StampShape) {
  const r = s.size / 2;
  const { x, y } = s;
  const outline = contrast(s.color);
  ctx.lineJoin = 'round';
  ctx.lineCap = 'round';
  switch (s.stamp) {
    case 'check':
    case 'cross': {
      const path = () => {
        ctx.beginPath();
        if (s.stamp === 'check') {
          ctx.moveTo(x - r * 0.75, y + r * 0.02);
          ctx.lineTo(x - r * 0.2, y + r * 0.6);
          ctx.lineTo(x + r * 0.8, y - r * 0.6);
        } else {
          ctx.moveTo(x - r * 0.6, y - r * 0.6);
          ctx.lineTo(x + r * 0.6, y + r * 0.6);
          ctx.moveTo(x + r * 0.6, y - r * 0.6);
          ctx.lineTo(x - r * 0.6, y + r * 0.6);
        }
      };
      ctx.strokeStyle = withAlpha(outline, 0.75);
      ctx.lineWidth = r * 0.42;
      path();
      ctx.stroke();
      ctx.strokeStyle = s.color;
      ctx.lineWidth = r * 0.26;
      path();
      ctx.stroke();
      break;
    }
    case 'star':
    case 'heart': {
      if (s.stamp === 'star') starPath(ctx, x, y, r);
      else heartPath(ctx, x, y, r);
      ctx.fillStyle = s.color;
      ctx.fill();
      ctx.strokeStyle = withAlpha(outline, 0.7);
      ctx.lineWidth = Math.max(2, r * 0.08);
      ctx.stroke();
      break;
    }
    case 'question':
    case 'exclaim': {
      ctx.beginPath();
      ctx.arc(x, y, r * 0.92, 0, Math.PI * 2);
      ctx.fillStyle = s.color;
      ctx.fill();
      ctx.fillStyle = contrast(s.color);
      ctx.font = `800 ${r * 1.3}px ${FONT}`;
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillText(s.stamp === 'question' ? '?' : '!', x, y + r * 0.06);
      break;
    }
  }
}

export function drawShape(ctx: CanvasRenderingContext2D, s: Shape, alpha = 1) {
  if (alpha <= 0) return;
  ctx.save();
  ctx.globalAlpha = alpha;
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';
  ctx.strokeStyle = s.color;
  ctx.fillStyle = s.color;
  ctx.lineWidth = strokeWidth(s);
  if (s.dashed && s.kind !== 'text' && s.kind !== 'marker' && s.kind !== 'stamp') {
    ctx.setLineDash([s.width * 3, s.width * 2.4]);
  }
  switch (s.kind) {
    case 'pen':
    case 'highlighter': {
      if (s.kind === 'highlighter') {
        ctx.strokeStyle = withAlpha(s.color, 0.38);
        ctx.lineCap = 'butt';
        ctx.lineJoin = 'round';
      }
      if (s.pts.length === 2) {
        ctx.beginPath();
        ctx.arc(s.pts[0], s.pts[1], strokeWidth(s) / 2, 0, Math.PI * 2);
        ctx.fillStyle = s.kind === 'highlighter' ? withAlpha(s.color, 0.38) : s.color;
        ctx.fill();
        break;
      }
      smoothPath(ctx, s.pts);
      ctx.stroke();
      break;
    }
    case 'line':
    case 'arrow':
    case 'double-arrow': {
      const size = headSize(s.width);
      const len = Math.hypot(s.x2 - s.x1, s.y2 - s.y1);
      let { x1, y1, x2, y2 } = s;
      // Stop the shaft under the head so the tip stays sharp.
      if (s.kind !== 'line' && len > size) {
        const ux = (s.x2 - s.x1) / len;
        const uy = (s.y2 - s.y1) / len;
        x2 = s.x2 - ux * size * 0.7;
        y2 = s.y2 - uy * size * 0.7;
        if (s.kind === 'double-arrow') {
          x1 = s.x1 + ux * size * 0.7;
          y1 = s.y1 + uy * size * 0.7;
        }
      }
      ctx.beginPath();
      ctx.moveTo(x1, y1);
      ctx.lineTo(x2, y2);
      ctx.stroke();
      ctx.setLineDash([]);
      if (s.kind !== 'line') arrowHead(ctx, s.x1, s.y1, s.x2, s.y2, s.width);
      if (s.kind === 'double-arrow') arrowHead(ctx, s.x2, s.y2, s.x1, s.y1, s.width);
      break;
    }
    case 'rect':
    case 'ellipse':
    case 'triangle':
    case 'diamond':
    case 'star':
    case 'hexagon':
    case 'callout': {
      if (s.kind === 'ellipse') {
        ctx.beginPath();
        ctx.ellipse(s.x + s.w / 2, s.y + s.h / 2, Math.max(0.5, s.w / 2), Math.max(0.5, s.h / 2), 0, 0, Math.PI * 2);
      } else {
        // Sharp corners stay sharp (miter); rounded ones are real arcs, which
        // meet the edges smoothly, so the miter only affects corners left sharp.
        ctx.lineJoin = 'miter';
        ctx.miterLimit = s.kind === 'star' ? 4 : 10;
        const pts = polygonPoints(s.kind, s);
        polyPath(ctx, pts, s.rounded ? vertexRadii(s.kind, pts, cornerRadius(s, s.radius)) : null);
      }
      const f = fillStyle(s);
      if (f) {
        ctx.fillStyle = f;
        ctx.fill();
      }
      if (s.fill !== 'solid') ctx.stroke();
      break;
    }
    case 'text': {
      ctx.font = textFont(s.size);
      ctx.textBaseline = 'top';
      ctx.lineWidth = Math.max(2, s.size / 9);
      ctx.strokeStyle = withAlpha(contrast(s.color), 0.8);
      const lines = s.text.split('\n');
      lines.forEach((l, i) => {
        const ty = s.y + i * s.size * 1.25 + s.size * 0.08;
        ctx.strokeText(l, s.x + 2, ty);
        ctx.fillText(l, s.x + 2, ty);
      });
      break;
    }
    case 'marker':
      drawMarker(ctx, s);
      break;
    case 'stamp':
      drawStamp(ctx, s);
      break;
  }
  ctx.restore();
}

export function drawSelection(ctx: CanvasRenderingContext2D, s: Shape) {
  const b = bounds(s);
  ctx.save();
  ctx.setLineDash([6, 4]);
  ctx.lineWidth = 1.5;
  ctx.strokeStyle = '#0a84ff';
  ctx.strokeRect(b.x - 4, b.y - 4, b.w + 8, b.h + 8);
  ctx.setLineDash([]);
  ctx.fillStyle = '#ffffff';
  for (const [cx, cy] of [
    [b.x - 4, b.y - 4],
    [b.x + b.w + 4, b.y - 4],
    [b.x - 4, b.y + b.h + 4],
    [b.x + b.w + 4, b.y + b.h + 4],
  ]) {
    ctx.beginPath();
    ctx.arc(cx, cy, 4, 0, Math.PI * 2);
    ctx.fill();
    ctx.stroke();
  }
  ctx.restore();
}
