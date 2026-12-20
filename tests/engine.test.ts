import { describe, expect, it } from 'vitest';
import {
  boxFrom,
  circleFrom,
  contrast,
  distToSegment,
  fadeAlpha,
  hitTest,
  isExpired,
  markerLabel,
  moveShape,
  nextMarkerNumber,
  pick,
  polygonPoints,
  simplify,
  snap45,
  withAlpha,
  type Shape,
} from '../src/overlay/engine';

const base = { id: 1, color: '#ff0000', width: 4, dashed: false, createdAt: 0, fadeMs: 0 };

describe('geometry', () => {
  it('builds boxes from any drag direction', () => {
    expect(boxFrom(10, 10, 50, 30)).toEqual({ x: 10, y: 10, w: 40, h: 20 });
    expect(boxFrom(50, 30, 10, 10)).toEqual({ x: 10, y: 10, w: 40, h: 20 });
  });
  it('makes squares with shift and grows from the centre with ctrl', () => {
    expect(boxFrom(0, 0, 40, 10, true)).toEqual({ x: 0, y: 0, w: 40, h: 40 });
    expect(boxFrom(0, 0, -10, 40, true)).toEqual({ x: -40, y: 0, w: 40, h: 40 });
    expect(boxFrom(100, 100, 120, 110, false, true)).toEqual({ x: 80, y: 90, w: 40, h: 20 });
  });
  it('draws circles from the centre', () => {
    expect(circleFrom(50, 50, 80, 90)).toEqual({ x: 0, y: 0, w: 100, h: 100 });
  });
  it('snaps lines to 45 degrees', () => {
    const [x, y] = snap45(0, 0, 100, 8);
    expect(y).toBeCloseTo(0, 6);
    expect(x).toBeCloseTo(Math.hypot(100, 8), 6);
    const [dx, dy] = snap45(0, 0, 50, 46);
    expect(dx).toBeCloseTo(dy, 6);
  });
  it('measures distance to a segment', () => {
    expect(distToSegment(5, 5, 0, 0, 10, 0)).toBe(5);
    expect(distToSegment(-3, 4, 0, 0, 10, 0)).toBe(5);
  });
  it('simplifies a stroke but keeps both ends', () => {
    const pts = [0, 0, 0.2, 0.1, 0.4, 0.1, 5, 5, 5.1, 5, 10, 10];
    const out = simplify(pts, 1.2);
    expect(out.slice(0, 2)).toEqual([0, 0]);
    expect(out.slice(-2)).toEqual([10, 10]);
    expect(out.length).toBeLessThan(pts.length);
  });
  it('gives every polygon shape the right number of corners', () => {
    const b = { x: 0, y: 0, w: 100, h: 80 };
    expect(polygonPoints('rect', b).length / 2).toBe(4);
    expect(polygonPoints('triangle', b).length / 2).toBe(3);
    expect(polygonPoints('diamond', b).length / 2).toBe(4);
    expect(polygonPoints('hexagon', b).length / 2).toBe(6);
    expect(polygonPoints('star', b).length / 2).toBe(10);
    expect(polygonPoints('callout', b).length / 2).toBe(7);
  });
});

describe('hit testing', () => {
  const rect: Shape = { ...base, kind: 'rect', x: 0, y: 0, w: 100, h: 50, fill: 'none' };
  const filled: Shape = { ...rect, id: 2, fill: 'solid' };
  const ellipse: Shape = { ...base, id: 3, kind: 'ellipse', x: 0, y: 0, w: 100, h: 100, fill: 'none' };
  const pen: Shape = { ...base, id: 4, kind: 'pen', pts: [0, 0, 100, 100] };
  const marker: Shape = { ...base, id: 5, kind: 'marker', x: 200, y: 200, n: 1, size: 30 };
  const diamond: Shape = { ...base, id: 6, kind: 'diamond', x: 0, y: 0, w: 100, h: 100, fill: 'none' };

  it('outlines are hit near the edge only', () => {
    expect(hitTest(rect, 50, 0)).toBe(true);
    expect(hitTest(rect, 50, 25)).toBe(false);
    expect(hitTest(filled, 50, 25)).toBe(true);
  });
  it('ellipses are hit on the curve', () => {
    expect(hitTest(ellipse, 50, 0)).toBe(true);
    expect(hitTest(ellipse, 50, 50)).toBe(false);
    expect(hitTest(ellipse, 1, 1)).toBe(false);
  });
  it('strokes, markers and diamonds', () => {
    expect(hitTest(pen, 50, 52)).toBe(true);
    expect(hitTest(pen, 50, 80)).toBe(false);
    expect(hitTest(marker, 205, 205)).toBe(true);
    expect(hitTest(diamond, 75, 25)).toBe(true);
    expect(hitTest(diamond, 50, 50)).toBe(false);
  });
  it('picks the topmost shape', () => {
    expect(pick([rect, filled], 50, 25)?.id).toBe(2);
    expect(pick([rect], 500, 500)).toBeNull();
  });
  it('moves shapes without changing the original', () => {
    const moved = moveShape(pen, 10, 5);
    expect(moved.kind === 'pen' && moved.pts).toEqual([10, 5, 110, 105]);
    expect(pen.kind === 'pen' && pen.pts).toEqual([0, 0, 100, 100]);
    const m2 = moveShape(rect, -5, 5);
    expect(m2.kind === 'rect' && [m2.x, m2.y]).toEqual([-5, 5]);
  });
});

describe('markers, fading, colour', () => {
  it('numbers markers after the highest one', () => {
    const m = (n: number): Shape => ({ ...base, id: n, kind: 'marker', x: 0, y: 0, n, size: 20 });
    expect(nextMarkerNumber([])).toBe(1);
    expect(nextMarkerNumber([m(1), m(4), m(2)])).toBe(5);
  });
  it('starts at the chosen number on an empty page', () => {
    const m = (n: number): Shape => ({ ...base, id: n, kind: 'marker', x: 0, y: 0, n, size: 20 });
    expect(nextMarkerNumber([], 5)).toBe(5);
    expect(nextMarkerNumber([m(5)], 5)).toBe(6);
  });
  it('writes numbers, letters and roman numerals', () => {
    expect(markerLabel(3, '123')).toBe('3');
    expect(markerLabel(1, 'ABC')).toBe('A');
    expect(markerLabel(26, 'ABC')).toBe('Z');
    expect(markerLabel(27, 'ABC')).toBe('AA');
    expect(markerLabel(28, 'abc')).toBe('ab');
    expect(markerLabel(4, 'roman')).toBe('iv');
    expect(markerLabel(14, 'roman')).toBe('xiv');
    expect(markerLabel(1994, 'roman')).toBe('mcmxciv');
  });
  it('hits a map pin on its head, above the point', () => {
    const pin: Shape = { ...base, kind: 'marker', x: 100, y: 100, n: 1, size: 30, style: 'pin', label: '1' };
    expect(hitTest(pin, 100, 72, 2)).toBe(true);
    expect(hitTest(pin, 100, 140, 2)).toBe(false);
  });
  it('fades out at the end of its life', () => {
    const s: Shape = { ...base, kind: 'pen', pts: [0, 0], createdAt: 1000, fadeMs: 2000 };
    expect(fadeAlpha(s, 1500)).toBe(1);
    expect(fadeAlpha(s, 2900)).toBeGreaterThan(0);
    expect(fadeAlpha(s, 2900)).toBeLessThan(1);
    expect(fadeAlpha(s, 3000)).toBe(0);
    expect(isExpired(s, 3001)).toBe(true);
    expect(isExpired({ ...s, fadeMs: 0 }, 99999)).toBe(false);
  });
  it('converts colours', () => {
    expect(withAlpha('#ff0000', 0.5)).toBe('rgba(255,0,0,0.5)');
    expect(withAlpha('#0f0', 1)).toBe('rgba(0,255,0,1)');
    expect(contrast('#ffffff')).toBe('#111111');
    expect(contrast('#101010')).toBe('#ffffff');
  });
});

describe('corner radius', () => {
  it('uses the chosen size but never more than half the short side', async () => {
    const { cornerRadius } = await import('../src/overlay/engine');
    expect(cornerRadius({ x: 0, y: 0, w: 200, h: 100 }, 16)).toBe(16);
    expect(cornerRadius({ x: 0, y: 0, w: 200, h: 40 }, 60)).toBe(20);
    expect(cornerRadius({ x: 0, y: 0, w: 200, h: 100 }, 0)).toBe(0);
  });
  it('falls back to an automatic size for older shapes', async () => {
    const { cornerRadius } = await import('../src/overlay/engine');
    expect(cornerRadius({ x: 0, y: 0, w: 100, h: 100 })).toBe(18);
  });
});

describe('per-corner radius', () => {
  it('gives a rectangle the chosen radius on every corner', async () => {
    const { polygonPoints, vertexRadii } = await import('../src/overlay/engine');
    const pts = polygonPoints('rect', { x: 0, y: 0, w: 300, h: 200 });
    expect(vertexRadii('rect', pts, 16)).toEqual([16, 16, 16, 16]);
  });
  it('keeps star points pointed', async () => {
    const { polygonPoints, vertexRadii } = await import('../src/overlay/engine');
    const box = { x: 0, y: 0, w: 110, h: 110 };
    const pts = polygonPoints('star', box);
    const radii = vertexRadii('star', pts, 16);
    expect(radii).toHaveLength(10);
    // Never more than a fifth of the star's short edges, and never the full radius.
    for (const r of radii) expect(r).toBeLessThanOrEqual(8);
  });
  it('leaves the speech bubble tail tip sharp', async () => {
    const { polygonPoints, vertexRadii } = await import('../src/overlay/engine');
    const pts = polygonPoints('callout', { x: 0, y: 0, w: 300, h: 180 });
    const radii = vertexRadii('callout', pts, 16);
    expect(radii[4]).toBe(0);
    expect(radii[0]).toBe(16);
  });
});
