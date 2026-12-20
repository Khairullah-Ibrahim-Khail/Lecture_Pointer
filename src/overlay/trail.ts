// Mouse trail effects: flame, smoke, comet, sparkle, bubbles, confetti,
// rainbow, neon line and electric.
// Particles live on their own canvas so the trail never forces a redraw of
// the drawings, and only the area that changed is cleared each frame.

import type { TrailStyle } from '../shared/types';

export interface TrailOptions {
  style: TrailStyle;
  color: string;
  /** Size multiplier, 1 = normal. */
  size: number;
  /** How long the trail lasts, in ms. */
  length: number;
  /** Keep the effect alive (burning, rising, circling) while the pointer rests. */
  idle: boolean;
}

/** Styles drawn as a ribbon through the pointer's path rather than as particles. */
const RIBBONS = new Set<TrailStyle>(['rainbow', 'line', 'electric']);

interface Particle {
  x: number;
  y: number;
  vx: number;
  vy: number;
  age: number;
  life: number;
  size: number;
  seed: number;
  hue: number;
}

interface Point {
  x: number;
  y: number;
  t: number;
}

const MAX_PARTICLES = 900;

// ---------------------------------------------------------------- colour helpers

function rgb(hex: string): [number, number, number] {
  let h = hex.replace('#', '');
  if (h.length === 3) h = h.split('').map((c) => c + c).join('');
  const v = parseInt(h.slice(0, 6), 16);
  if (Number.isNaN(v)) return [255, 122, 24];
  return [(v >> 16) & 255, (v >> 8) & 255, v & 255];
}

function mix(a: [number, number, number], b: [number, number, number], k: number): [number, number, number] {
  return [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];
}

/** Round a colour so similar particles share one cached sprite. */
function quant(c: [number, number, number]): [number, number, number] {
  return [Math.min(255, Math.round(c[0] / 8) * 8), Math.min(255, Math.round(c[1] / 8) * 8), Math.min(255, Math.round(c[2] / 8) * 8)];
}

function css(c: [number, number, number], a = 1) {
  return `rgba(${Math.round(c[0])},${Math.round(c[1])},${Math.round(c[2])},${a})`;
}

function hueOf(hex: string): number {
  const [r, g, b] = rgb(hex).map((v) => v / 255);
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  if (max === min) return 0;
  const d = max - min;
  let h = max === r ? (g - b) / d + (g < b ? 6 : 0) : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return h * 60;
}

// ---------------------------------------------------------------- sprites

const SPRITE = 64;
const sprites = new Map<string, HTMLCanvasElement>();

/** A soft round blob in one colour, drawn once and reused for every particle. */
function blob(c: [number, number, number], hardness = 0.25): HTMLCanvasElement {
  const key = `${c.map(Math.round).join(',')}/${hardness}`;
  let s = sprites.get(key);
  if (s) return s;
  s = document.createElement('canvas');
  s.width = s.height = SPRITE;
  const g = s.getContext('2d')!;
  const r = SPRITE / 2;
  const grad = g.createRadialGradient(r, r, 0, r, r, r);
  grad.addColorStop(0, css(c, 1));
  grad.addColorStop(hardness, css(c, 0.85));
  grad.addColorStop(0.6, css(c, 0.25));
  grad.addColorStop(1, css(c, 0));
  g.fillStyle = grad;
  g.fillRect(0, 0, SPRITE, SPRITE);
  if (sprites.size > 64) sprites.clear();
  sprites.set(key, s);
  return s;
}

// ---------------------------------------------------------------- the trail

export class Trail {
  private ctx: CanvasRenderingContext2D;
  private parts: Particle[] = [];
  private points: Point[] = [];
  private last: Point | null = null;
  private lastMove = 0;
  private lastStep = 0;
  private dirty: { x0: number; y0: number; x1: number; y1: number } | null = null;
  private dpr = 1;
  private opts: TrailOptions = { style: 'flame', color: '#ff7a18', size: 1, length: 650, idle: true };
  private spin = 0;

  constructor(private canvas: HTMLCanvasElement) {
    this.ctx = canvas.getContext('2d')!;
  }

  setOptions(o: TrailOptions) {
    if (o.style !== this.opts.style) this.clear();
    this.opts = o;
  }

  resize(width: number, height: number, dpr: number) {
    this.dpr = dpr;
    this.canvas.width = Math.round(width * dpr);
    this.canvas.height = Math.round(height * dpr);
    this.dirty = null;
  }

  /** The pointer left this screen: let what is there fade, start nothing new. */
  leave() {
    this.last = null;
  }

  clear() {
    this.parts.length = 0;
    this.points.length = 0;
    this.last = null;
    this.ctx.setTransform(1, 0, 0, 1, 0, 0);
    this.ctx.clearRect(0, 0, this.canvas.width, this.canvas.height);
    this.dirty = null;
  }

  /** The pointer moved to (x, y) (CSS pixels). */
  move(x: number, y: number, now: number) {
    const prev = this.last;
    this.last = { x, y, t: now };
    this.lastMove = now;
    this.points.push({ x, y, t: now });
    if (this.points.length > 400) this.points.splice(0, this.points.length - 400);
    if (!prev) return;
    const dx = x - prev.x;
    const dy = y - prev.y;
    const dist = Math.hypot(dx, dy);
    if (dist < 0.5) return;
    if (dist > 600) return; // jumped to another screen edge: no streak across the screen
    const dt = Math.max(1, now - prev.t);
    const st = this.opts.style;
    if (RIBBONS.has(st)) return; // drawn from the point list
    // Spread new particles evenly along the path so fast moves leave no gaps.
    const spacing = ({ flame: 3, smoke: 7, comet: 3, sparkle: 9, bubbles: 22, confetti: 12 } as Record<string, number>)[st] * this.opts.size;
    const n = Math.min(40, Math.max(1, Math.floor(dist / spacing)));
    for (let i = 1; i <= n; i++) {
      const k = i / n;
      this.spawn(prev.x + dx * k, prev.y + dy * k, dx / dt, dy / dt);
    }
  }

  private rand(a: number, b: number) {
    return a + Math.random() * (b - a);
  }

  private spawn(x: number, y: number, mvx: number, mvy: number) {
    if (this.parts.length >= MAX_PARTICLES) this.parts.splice(0, this.parts.length - MAX_PARTICLES + 1);
    const o = this.opts;
    const z = o.size;
    const L = o.length;
    const base = hueOf(o.color);
    const p: Particle = { x, y, vx: 0, vy: 0, age: 0, life: L, size: 10 * z, seed: Math.random() * 1000, hue: base };
    switch (o.style) {
      case 'flame':
        // Tongues of fire: born at the pointer, they rise, sway and burn out.
        p.x += this.rand(-5, 5) * z;
        p.y += this.rand(-2, 4) * z;
        p.vx = -mvx * 0.025 + this.rand(-0.025, 0.025);
        p.vy = -mvy * 0.02 - this.rand(0.07, 0.15);
        p.life = L * this.rand(0.45, 0.8);
        p.size = this.rand(13, 22) * z;
        break;
      case 'smoke':
        // Soft puffs that drift upwards and spread out as they cool.
        p.x += this.rand(-5, 5) * z;
        p.vx = -mvx * 0.02 + this.rand(-0.015, 0.015);
        p.vy = -this.rand(0.05, 0.1);
        p.life = L * this.rand(1.8, 2.8);
        p.size = this.rand(9, 15) * z;
        break;
      case 'comet':
        p.vx = -mvx * 0.12 + this.rand(-0.03, 0.03);
        p.vy = -mvy * 0.12 + this.rand(-0.03, 0.03);
        p.life = L * this.rand(0.5, 1);
        p.size = this.rand(7, 12) * z;
        break;
      case 'sparkle':
        p.x += this.rand(-6, 6) * z;
        p.y += this.rand(-6, 6) * z;
        p.vx = this.rand(-0.08, 0.08);
        p.vy = this.rand(-0.12, 0.02);
        p.life = L * this.rand(0.8, 1.4);
        p.size = this.rand(3.5, 7.5) * z;
        p.hue = base + this.rand(-25, 25);
        break;
      case 'bubbles':
        p.x += this.rand(-6, 6) * z;
        p.vx = this.rand(-0.02, 0.02);
        p.vy = -this.rand(0.03, 0.08);
        p.life = L * this.rand(1.4, 2.4);
        p.size = this.rand(4, 11) * z;
        break;
      case 'confetti':
        p.x += this.rand(-6, 6) * z;
        p.vx = this.rand(-0.09, 0.09);
        p.vy = -this.rand(0.08, 0.2);
        p.life = L * this.rand(1.4, 2.2);
        p.size = this.rand(7, 12) * z;
        p.hue = Math.random() < 0.35 ? base : this.rand(0, 360);
        break;
      default:
        break;
    }
    this.parts.push(p);
  }

  /**
   * While the pointer rests: with "keep alive" the flame keeps burning, smoke keeps
   * rising, sparkles keep twinkling and ribbons circle the pointer; without it the
   * effect simply fades out.
   */
  private idleSpawn(now: number, dt: number) {
    const st = this.opts.style;
    if (!this.last || !this.opts.idle) return;
    if (now - this.lastMove < 40) return; // still moving: move() spawns
    const z = this.opts.size;
    if (RIBBONS.has(st)) {
      // A small orbit around the pointer keeps the ribbon alive.
      this.spin += dt * 0.009;
      const r = 16 * z;
      this.points.push({ x: this.last.x + Math.cos(this.spin) * r, y: this.last.y + Math.sin(this.spin) * r, t: now });
      if (this.points.length > 400) this.points.splice(0, this.points.length - 400);
      return;
    }
    const rate = ({ flame: 0.3, smoke: 0.045, comet: 0.08, sparkle: 0.05, bubbles: 0.012, confetti: 0.02 } as Record<string, number>)[st] * dt;
    let n = Math.floor(rate);
    if (Math.random() < rate - n) n++;
    for (let i = 0; i < n; i++) this.spawn(this.last.x, this.last.y, 0, 0);
  }

  /** Is there anything left to animate? */
  get busy(): boolean {
    return this.parts.length > 0 || this.points.length > 0 || (this.last !== null && this.opts.idle);
  }

  /** Advance and draw one frame. Returns true while more frames are needed. */
  step(now: number): boolean {
    const dt = this.lastStep ? Math.min(50, now - this.lastStep) : 16;
    this.lastStep = now;
    this.idleSpawn(now, dt);
    this.update(dt);
    const L = this.opts.length;
    while (this.points.length && now - this.points[0].t > L) this.points.shift();
    this.render(now);
    const more = this.busy;
    if (!more) this.lastStep = 0;
    return more;
  }

  private update(dt: number) {
    const st = this.opts.style;
    const z = this.opts.size;
    let w = 0;
    for (const p of this.parts) {
      p.age += dt;
      if (p.age >= p.life) continue;
      switch (st) {
        case 'flame':
          // Hot gas speeds up as it rises, and flickers sideways.
          p.vy -= 0.0007 * dt;
          p.vx += Math.sin(p.seed + p.age * 0.03) * 0.0017 * dt;
          p.vx *= 0.94;
          break;
        case 'smoke':
          p.vy -= 0.00006 * dt;
          p.vx += Math.sin(p.seed + p.age * 0.005) * 0.0005 * dt;
          p.vx *= 0.985;
          break;
        case 'comet':
          p.vx *= 0.96;
          p.vy *= 0.96;
          break;
        case 'sparkle':
          p.vy += 0.00035 * dt;
          p.vx *= 0.99;
          break;
        case 'bubbles':
          p.vx += Math.sin(p.seed + p.age * 0.008) * 0.0004 * dt;
          p.vx *= 0.98;
          p.vy -= 0.00002 * dt;
          break;
        case 'confetti':
          // Thrown up, then fluttering down.
          p.vy += 0.0005 * dt;
          p.vy = Math.min(p.vy, 0.09);
          p.vx = p.vx * 0.985 + Math.sin(p.seed + p.age * 0.01) * 0.0006 * dt;
          break;
      }
      p.x += p.vx * dt * z;
      p.y += p.vy * dt * z;
      this.parts[w++] = p;
    }
    this.parts.length = w;
  }

  private render(now: number) {
    const ctx = this.ctx;
    const d = this.dpr;
    // Clear only what was drawn last frame.
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    if (this.dirty) {
      const { x0, y0, x1, y1 } = this.dirty;
      ctx.clearRect(Math.floor(x0 * d) - 2, Math.floor(y0 * d) - 2, Math.ceil((x1 - x0) * d) + 4, Math.ceil((y1 - y0) * d) + 4);
    }
    ctx.setTransform(d, 0, 0, d, 0, 0);
    let x0 = Infinity;
    let y0 = Infinity;
    let x1 = -Infinity;
    let y1 = -Infinity;
    const grow = (x: number, y: number, r: number) => {
      if (x - r < x0) x0 = x - r;
      if (y - r < y0) y0 = y - r;
      if (x + r > x1) x1 = x + r;
      if (y + r > y1) y1 = y + r;
    };
    const o = this.opts;
    const st = o.style;

    if (st === 'electric') {
      this.renderElectric(now, grow);
    } else if (st === 'rainbow' || st === 'line') {
      const pts = this.points;
      if (pts.length > 2) {
        // A smooth ribbon: curves through the midpoints, so pieces meet without beads or gaps.
        ctx.save();
        ctx.lineCap = 'butt';
        const base = rgb(o.color);
        const passes: [number, (a: number, t: number) => string][] =
          st === 'rainbow'
            ? [[1, (a, t) => `hsla(${(t * 0.35) % 360},95%,52%,${a * 0.95})`]]
            : [
                [2.4, (a) => css(base, a * 0.22)],
                [1, (a) => css(base, a * 0.95)],
                [0.35, (a) => css(mix(base, [255, 255, 255], 0.55), a)],
              ];
        for (const [wk, color] of passes) {
          for (let i = 1; i < pts.length - 1; i++) {
            const a = 1 - (now - pts[i].t) / o.length;
            if (a <= 0) continue;
            const m0x = (pts[i - 1].x + pts[i].x) / 2;
            const m0y = (pts[i - 1].y + pts[i].y) / 2;
            const m1x = (pts[i].x + pts[i + 1].x) / 2;
            const m1y = (pts[i].y + pts[i + 1].y) / 2;
            const wdt = (2 + a * 8) * o.size * wk;
            ctx.beginPath();
            ctx.moveTo(m0x, m0y);
            ctx.quadraticCurveTo(pts[i].x, pts[i].y, m1x, m1y);
            ctx.strokeStyle = color(a, pts[i].t);
            ctx.lineWidth = wdt;
            ctx.stroke();
            grow(pts[i].x, pts[i].y, wdt + 2);
          }
        }
        // Round off the head of the ribbon at the pointer.
        const h = pts[pts.length - 1];
        const hw = 5 * o.size;
        ctx.fillStyle = st === 'rainbow' ? `hsl(${(h.t * 0.35) % 360},95%,52%)` : css(base, 0.95);
        ctx.beginPath();
        ctx.arc(h.x, h.y, hw, 0, Math.PI * 2);
        ctx.fill();
        grow(h.x, h.y, hw + 2);
        ctx.restore();
      }
    } else if (this.parts.length) {
      const base = rgb(o.color);
      ctx.save();
      for (const p of this.parts) {
        const k = p.age / p.life;
        let r = p.size;
        let alpha = 1;
        let sprite: HTMLCanvasElement;
        switch (st) {
          case 'flame': {
            // Hot yellow core, then the chosen colour, then deep red as it burns out.
            // Normal blending keeps the fire visible on white slides as well as dark ones.
            const core = mix(base, [255, 236, 140], 0.65);
            const ember = mix(base, [170, 24, 8], 0.7);
            const c = k < 0.25 ? mix(core, base, k / 0.25) : mix(base, ember, Math.min(1, (k - 0.25) / 0.55));
            sprite = blob(quant(c), 0.18);
            // Wide and bright at the base, thin tips at the top: the shape of a tongue of fire.
            r = p.size * (k < 0.08 ? 0.7 + k * 3.75 : Math.pow(1 - (k - 0.08) / 0.92, 0.6));
            alpha = Math.pow(1 - k, 0.8) * 0.6;
            break;
          }
          case 'smoke': {
            const grey = mix(base, [120, 120, 124], 0.45);
            sprite = blob(quant(grey), 0);
            r = p.size * (1 + k * 2.8);
            alpha = Math.sin(Math.PI * Math.min(1, k * 1.1)) * 0.2;
            break;
          }
          case 'comet': {
            sprite = blob(k < 0.2 ? mix(base, [255, 255, 255], 0.7) : base, 0.3);
            r = p.size * (1 - k * 0.8);
            alpha = (1 - k) * 0.8;
            break;
          }
          case 'sparkle': {
            alpha = (1 - k) * (0.55 + 0.45 * Math.sin(p.seed + p.age * 0.05));
            const s = p.size * (1 - k * 0.5);
            ctx.globalAlpha = Math.max(0, alpha);
            ctx.fillStyle = `hsl(${p.hue},100%,${48 + 10 * (1 - k)}%)`;
            this.star(p.x, p.y, s);
            ctx.fillStyle = 'rgba(255,255,255,0.9)';
            this.star(p.x, p.y, s * 0.4);
            grow(p.x, p.y, s * 2.2);
            continue;
          }
          case 'confetti': {
            const flip = Math.cos(p.seed + p.age * 0.012);
            ctx.globalAlpha = k > 0.75 ? (1 - k) / 0.25 : 1;
            ctx.fillStyle = `hsl(${p.hue},90%,55%)`;
            ctx.save();
            ctx.translate(p.x, p.y);
            ctx.rotate(p.seed + p.age * 0.006);
            ctx.fillRect(-p.size / 2, (-p.size * 0.35) * Math.abs(flip), p.size, p.size * 0.7 * Math.max(0.3, Math.abs(flip)));
            ctx.restore();
            grow(p.x, p.y, p.size + 2);
            continue;
          }
          case 'bubbles': {
            const pop = k > 0.85 ? (k - 0.85) / 0.15 : 0;
            const rr = p.size * (1 + k * 0.4) * (1 + pop * 0.5);
            ctx.globalAlpha = (1 - pop) * 0.85;
            ctx.strokeStyle = css(mix(base, [255, 255, 255], 0.3), 1);
            ctx.lineWidth = Math.max(1, rr * 0.12);
            ctx.fillStyle = css(base, 0.12);
            ctx.beginPath();
            ctx.arc(p.x, p.y, rr, 0, Math.PI * 2);
            ctx.fill();
            ctx.stroke();
            ctx.fillStyle = 'rgba(255,255,255,0.8)';
            ctx.beginPath();
            ctx.arc(p.x - rr * 0.35, p.y - rr * 0.35, rr * 0.2, 0, Math.PI * 2);
            ctx.fill();
            grow(p.x, p.y, rr + 2);
            continue;
          }
          default:
            continue;
        }
        if (r <= 0.3 || alpha <= 0.004) continue;
        ctx.globalAlpha = Math.min(1, alpha);
        const s = r * 2;
        ctx.drawImage(sprite, p.x - r, p.y - r, s, s);
        grow(p.x, p.y, r + 1);
      }
      ctx.restore();
    }
    this.dirty = x0 === Infinity ? null : { x0, y0, x1, y1 };
  }

  /** A flickering lightning bolt along the pointer's path. */
  private renderElectric(now: number, grow: (x: number, y: number, r: number) => void) {
    const pts = this.points;
    if (pts.length < 2) return;
    const ctx = this.ctx;
    const o = this.opts;
    const base = rgb(o.color);
    // Use every few points and jitter them sideways, freshly each frame.
    const path: [number, number, number][] = [];
    const step = Math.max(1, Math.floor(pts.length / 40));
    for (let i = 0; i < pts.length; i += step) {
      const a = 1 - (now - pts[i].t) / o.length;
      if (a <= 0) continue;
      const j = (i === pts.length - 1 ? 0 : 7) * o.size * a;
      path.push([pts[i].x + this.rand(-j, j), pts[i].y + this.rand(-j, j), a]);
    }
    const last = pts[pts.length - 1];
    path.push([last.x, last.y, 1]);
    if (path.length < 2) return;
    ctx.save();
    ctx.lineJoin = 'miter';
    ctx.lineCap = 'round';
    for (const [w, color] of [
      [7, css(base, 0.18)],
      [3, css(base, 0.85)],
      [1.2, 'rgba(255,255,255,0.95)'],
    ] as [number, string][]) {
      for (let i = 1; i < path.length; i++) {
        ctx.globalAlpha = path[i][2];
        ctx.strokeStyle = color;
        ctx.lineWidth = w * o.size;
        ctx.beginPath();
        ctx.moveTo(path[i - 1][0], path[i - 1][1]);
        ctx.lineTo(path[i][0], path[i][1]);
        ctx.stroke();
      }
    }
    ctx.restore();
    for (const p of path) grow(p[0], p[1], 10 * o.size);
  }

  /** A four-point twinkle star. */
  private star(x: number, y: number, s: number) {
    const ctx = this.ctx;
    const i = s * 0.28;
    ctx.beginPath();
    ctx.moveTo(x, y - s * 2);
    ctx.quadraticCurveTo(x + i, y - i, x + s * 2, y);
    ctx.quadraticCurveTo(x + i, y + i, x, y + s * 2);
    ctx.quadraticCurveTo(x - i, y + i, x - s * 2, y);
    ctx.quadraticCurveTo(x - i, y - i, x, y - s * 2);
    ctx.fill();
  }
}
