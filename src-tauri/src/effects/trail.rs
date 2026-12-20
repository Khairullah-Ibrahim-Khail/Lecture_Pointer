//! Mouse trail effects: flame, smoke, comet, sparkle, bubbles, confetti,
//! rainbow, neon line and electric.
//!
//! Positions are screen pixels. Sizes and speeds are given in logical pixels
//! (as in the settings) and multiplied by the trail size and the screen scale.
//! Each frame: `step` moves everything, `prepare` works out what to draw and
//! the smallest box around it (so the window can be just that big), and
//! `render` draws it into premultiplied BGRA pixels.

use std::collections::VecDeque;

use tiny_skia::{Color, FillRule, LineCap, LineJoin, Paint, PathBuilder, PixmapMut, Rect, Stroke, Transform};

use super::{Rgb, TrailOptions, TrailStyle};

const MAX_PARTICLES: usize = 900;
const MAX_POINTS: usize = 400;
/// Largest soft blob radius, in screen pixels.
const MAX_BLOB: i32 = 160;

struct Particle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    age: f32,
    life: f32,
    size: f32,
    seed: f32,
    hue: f32,
}

#[derive(Clone, Copy)]
struct Point {
    x: f32,
    y: f32,
    t: f64,
}

/// One thing to draw this frame. Colours are RGB 0..255, alpha 0..1.
enum Draw {
    /// A soft round blob (flame, smoke, comet); `kind` picks the softness.
    Blob { x: f32, y: f32, r: f32, rgb: [f32; 3], alpha: f32, kind: usize },
    Star { x: f32, y: f32, s: f32, rgb: [f32; 3], alpha: f32 },
    Confetti { x: f32, y: f32, angle: f32, w: f32, top: f32, h: f32, rgb: [f32; 3], alpha: f32 },
    Bubble { x: f32, y: f32, r: f32, base: [f32; 3], alpha: f32, line: f32 },
    /// A curved piece of ribbon from `m0` to `m1`, bent towards `c`.
    Curve { m0: (f32, f32), c: (f32, f32), m1: (f32, f32), width: f32, rgb: [f32; 3], alpha: f32 },
    /// A straight piece of lightning with round ends.
    Segment { a: (f32, f32), b: (f32, f32), width: f32, rgb: [f32; 3], alpha: f32 },
    Dot { x: f32, y: f32, r: f32, rgb: [f32; 3], alpha: f32 },
}

/// Softness of the blob kinds: flame, smoke, comet.
const HARDNESS: [f32; 3] = [0.18, 0.0, 0.3];

/// A small fast random number generator (xorshift*).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        ((x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32) / (1u64 << 24) as f32
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + self.next() * (b - a)
    }
}

fn mix(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k]
}

fn rgbf(c: Rgb) -> [f32; 3] {
    [c[0] as f32, c[1] as f32, c[2] as f32]
}

fn hue_of(c: Rgb) -> f32 {
    let [r, g, b] = [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0];
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    if max == min {
        return 0.0;
    }
    let d = max - min;
    let h = if max == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    h * 60.0
}

/// CSS hsl(h, s%, l%) to RGB 0..255.
fn hsl(h: f32, s: f32, l: f32) -> [f32; 3] {
    let h = h.rem_euclid(360.0) / 360.0;
    let (s, l) = (s / 100.0, l / 100.0);
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let f = |t: f32| {
        let t = t.rem_euclid(1.0);
        255.0
            * if t < 1.0 / 6.0 {
                p + (q - p) * 6.0 * t
            } else if t < 0.5 {
                q
            } else if t < 2.0 / 3.0 {
                p + (q - p) * (2.0 / 3.0 - t) * 6.0
            } else {
                p
            }
    };
    [f(h + 1.0 / 3.0), f(h), f(h - 1.0 / 3.0)]
}

const WHITE: [f32; 3] = [255.0, 255.0, 255.0];

fn is_ribbon(s: TrailStyle) -> bool {
    matches!(s, TrailStyle::Rainbow | TrailStyle::Line | TrailStyle::Electric)
}

/// The smallest box around everything drawn.
struct Bounds {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
}

impl Bounds {
    fn grow(&mut self, x: f32, y: f32, r: f32) {
        self.x0 = self.x0.min(x - r);
        self.y0 = self.y0.min(y - r);
        self.x1 = self.x1.max(x + r);
        self.y1 = self.y1.max(y + r);
    }
}

pub struct Trail {
    parts: Vec<Particle>,
    points: VecDeque<Point>,
    last: Option<Point>,
    last_move: f64,
    last_step: Option<f64>,
    opts: TrailOptions,
    spin: f32,
    scale: f32,
    rng: Rng,
    draws: Vec<Draw>,
    /// Soft blob pictures by softness and whole-pixel radius, made when first needed.
    masks: [Vec<Option<Box<[u8]>>>; 3],
}

impl Trail {
    pub fn new(opts: TrailOptions, seed: u64) -> Self {
        Trail {
            parts: Vec::new(),
            points: VecDeque::new(),
            last: None,
            last_move: 0.0,
            last_step: None,
            opts,
            spin: 0.0,
            scale: 1.0,
            rng: Rng(seed | 1),
            draws: Vec::new(),
            masks: [Vec::new(), Vec::new(), Vec::new()],
        }
    }

    pub fn set_options(&mut self, o: TrailOptions) {
        if o.style != self.opts.style {
            self.clear();
        }
        self.opts = o;
    }

    pub fn clear(&mut self) {
        self.parts.clear();
        self.points.clear();
        self.last = None;
        self.last_step = None;
        self.draws.clear();
    }

    /// Is there anything left to animate?
    pub fn busy(&self) -> bool {
        !self.parts.is_empty() || !self.points.is_empty() || (self.last.is_some() && self.opts.idle)
    }

    /// The pointer moved to (x, y) at `now` ms; `scale` is the screen scale there.
    pub fn move_to(&mut self, x: f32, y: f32, now: f64, scale: f32) {
        self.scale = scale.max(0.5);
        let prev = self.last.replace(Point { x, y, t: now });
        self.last_move = now;
        self.points.push_back(Point { x, y, t: now });
        while self.points.len() > MAX_POINTS {
            self.points.pop_front();
        }
        let Some(prev) = prev else { return };
        let (dx, dy) = (x - prev.x, y - prev.y);
        let dist = dx.hypot(dy);
        if dist < 0.5 || dist > 600.0 * self.scale {
            return; // not moved, or jumped across screens: no streak
        }
        let st = self.opts.style;
        if is_ribbon(st) {
            return; // drawn from the point list
        }
        let dt = ((now - prev.t) as f32).max(1.0);
        let zs = self.opts.size * self.scale;
        // Spread new particles evenly along the path so fast moves leave no gaps.
        let spacing = match st {
            TrailStyle::Flame | TrailStyle::Comet => 3.0,
            TrailStyle::Smoke => 7.0,
            TrailStyle::Sparkle => 9.0,
            TrailStyle::Bubbles => 22.0,
            _ => 12.0,
        } * zs;
        let n = ((dist / spacing).floor() as usize).clamp(1, 40);
        // Pointer speed in logical pixels per ms.
        let (mvx, mvy) = (dx / dt / self.scale, dy / dt / self.scale);
        for i in 1..=n {
            let k = i as f32 / n as f32;
            self.spawn(prev.x + dx * k, prev.y + dy * k, mvx, mvy);
        }
    }

    fn spawn(&mut self, x: f32, y: f32, mvx: f32, mvy: f32) {
        if self.parts.len() >= MAX_PARTICLES {
            let extra = self.parts.len() + 1 - MAX_PARTICLES;
            self.parts.drain(0..extra);
        }
        let z = self.opts.size * self.scale;
        let len = self.opts.length;
        let base = hue_of(self.opts.color);
        let r = &mut self.rng;
        let mut p = Particle { x, y, vx: 0.0, vy: 0.0, age: 0.0, life: len, size: 10.0 * z, seed: r.next() * 1000.0, hue: base };
        match self.opts.style {
            TrailStyle::Flame => {
                // Tongues of fire: born at the pointer, they rise, sway and burn out.
                p.x += r.range(-5.0, 5.0) * z;
                p.y += r.range(-2.0, 4.0) * z;
                p.vx = -mvx * 0.025 + r.range(-0.025, 0.025);
                p.vy = -mvy * 0.02 - r.range(0.07, 0.15);
                p.life = len * r.range(0.45, 0.8);
                p.size = r.range(13.0, 22.0) * z;
            }
            TrailStyle::Smoke => {
                // Soft puffs that drift upwards and spread out as they cool.
                p.x += r.range(-5.0, 5.0) * z;
                p.vx = -mvx * 0.02 + r.range(-0.015, 0.015);
                p.vy = -r.range(0.05, 0.1);
                p.life = len * r.range(1.8, 2.8);
                p.size = r.range(9.0, 15.0) * z;
            }
            TrailStyle::Comet => {
                p.vx = -mvx * 0.12 + r.range(-0.03, 0.03);
                p.vy = -mvy * 0.12 + r.range(-0.03, 0.03);
                p.life = len * r.range(0.5, 1.0);
                p.size = r.range(7.0, 12.0) * z;
            }
            TrailStyle::Sparkle => {
                p.x += r.range(-6.0, 6.0) * z;
                p.y += r.range(-6.0, 6.0) * z;
                p.vx = r.range(-0.08, 0.08);
                p.vy = r.range(-0.12, 0.02);
                p.life = len * r.range(0.8, 1.4);
                p.size = r.range(3.5, 7.5) * z;
                p.hue = base + r.range(-25.0, 25.0);
            }
            TrailStyle::Bubbles => {
                p.x += r.range(-6.0, 6.0) * z;
                p.vx = r.range(-0.02, 0.02);
                p.vy = -r.range(0.03, 0.08);
                p.life = len * r.range(1.4, 2.4);
                p.size = r.range(4.0, 11.0) * z;
            }
            TrailStyle::Confetti => {
                p.x += r.range(-6.0, 6.0) * z;
                p.vx = r.range(-0.09, 0.09);
                p.vy = -r.range(0.08, 0.2);
                p.life = len * r.range(1.4, 2.2);
                p.size = r.range(7.0, 12.0) * z;
                p.hue = if r.next() < 0.35 { base } else { r.range(0.0, 360.0) };
            }
            _ => {}
        }
        self.parts.push(p);
    }

    /// While the pointer rests: with "keep alive" the flame keeps burning, smoke
    /// keeps rising, sparkles keep twinkling and ribbons circle the pointer;
    /// without it the effect simply fades out.
    fn idle_spawn(&mut self, now: f64, dt: f32) {
        let Some(last) = self.last else { return };
        if !self.opts.idle || now - self.last_move < 40.0 {
            return; // still moving: move_to() spawns
        }
        let st = self.opts.style;
        let zs = self.opts.size * self.scale;
        if is_ribbon(st) {
            // A small orbit around the pointer keeps the ribbon alive.
            self.spin += dt * 0.009;
            let r = 16.0 * zs;
            self.points.push_back(Point { x: last.x + self.spin.cos() * r, y: last.y + self.spin.sin() * r, t: now });
            while self.points.len() > MAX_POINTS {
                self.points.pop_front();
            }
            return;
        }
        let per_ms = match st {
            TrailStyle::Flame => 0.3,
            TrailStyle::Smoke => 0.045,
            TrailStyle::Comet => 0.08,
            TrailStyle::Sparkle => 0.05,
            TrailStyle::Bubbles => 0.012,
            _ => 0.02,
        };
        let rate = per_ms * dt;
        let mut n = rate.floor() as usize;
        if self.rng.next() < rate - n as f32 {
            n += 1;
        }
        for _ in 0..n {
            self.spawn(last.x, last.y, 0.0, 0.0);
        }
    }

    /// Advance one frame. Returns true while more frames are needed.
    pub fn step(&mut self, now: f64) -> bool {
        let dt = self.last_step.map(|t| ((now - t) as f32).clamp(0.0, 50.0)).unwrap_or(16.0);
        self.last_step = Some(now);
        self.idle_spawn(now, dt);
        self.update(dt);
        let len = self.opts.length as f64;
        while self.points.front().is_some_and(|p| now - p.t > len) {
            self.points.pop_front();
        }
        let busy = self.busy();
        if !busy {
            self.last_step = None;
        }
        busy
    }

    fn update(&mut self, dt: f32) {
        let st = self.opts.style;
        let zs = self.opts.size * self.scale;
        self.parts.retain_mut(|p| {
            p.age += dt;
            if p.age >= p.life {
                return false;
            }
            match st {
                TrailStyle::Flame => {
                    // Hot gas speeds up as it rises, and flickers sideways.
                    p.vy -= 0.0007 * dt;
                    p.vx += (p.seed + p.age * 0.03).sin() * 0.0017 * dt;
                    p.vx *= 0.94;
                }
                TrailStyle::Smoke => {
                    p.vy -= 0.00006 * dt;
                    p.vx += (p.seed + p.age * 0.005).sin() * 0.0005 * dt;
                    p.vx *= 0.985;
                }
                TrailStyle::Comet => {
                    p.vx *= 0.96;
                    p.vy *= 0.96;
                }
                TrailStyle::Sparkle => {
                    p.vy += 0.00035 * dt;
                    p.vx *= 0.99;
                }
                TrailStyle::Bubbles => {
                    p.vx += (p.seed + p.age * 0.008).sin() * 0.0004 * dt;
                    p.vx *= 0.98;
                    p.vy -= 0.00002 * dt;
                }
                TrailStyle::Confetti => {
                    // Thrown up, then fluttering down.
                    p.vy += 0.0005 * dt;
                    p.vy = p.vy.min(0.09);
                    p.vx = p.vx * 0.985 + (p.seed + p.age * 0.01).sin() * 0.0006 * dt;
                }
                _ => {}
            }
            p.x += p.vx * dt * zs;
            p.y += p.vy * dt * zs;
            true
        });
    }

    /// Work out what to draw at `now`, and the box (left, top, right, bottom)
    /// around it in screen pixels, or `None` when there is nothing to draw.
    pub fn prepare(&mut self, now: f64) -> Option<[i32; 4]> {
        let mut draws = std::mem::take(&mut self.draws);
        draws.clear();
        let mut b = Bounds { x0: f32::MAX, y0: f32::MAX, x1: f32::MIN, y1: f32::MIN };
        match self.opts.style {
            TrailStyle::Electric => self.prepare_electric(now, &mut draws, &mut b),
            TrailStyle::Rainbow | TrailStyle::Line => self.prepare_ribbon(now, &mut draws, &mut b),
            _ => self.prepare_particles(&mut draws, &mut b),
        }
        self.draws = draws;
        if self.draws.is_empty() || b.x0 > b.x1 {
            return None;
        }
        Some([(b.x0.floor() as i32) - 2, (b.y0.floor() as i32) - 2, (b.x1.ceil() as i32) + 2, (b.y1.ceil() as i32) + 2])
    }

    fn prepare_particles(&self, out: &mut Vec<Draw>, b: &mut Bounds) {
        let o = &self.opts;
        let base = rgbf(o.color);
        let min_r = 0.3 * self.scale;
        for p in &self.parts {
            let k = p.age / p.life;
            match o.style {
                TrailStyle::Flame => {
                    // Hot yellow core, then the chosen colour, then deep red as it burns out.
                    let core = mix(base, [255.0, 236.0, 140.0], 0.65);
                    let ember = mix(base, [170.0, 24.0, 8.0], 0.7);
                    let rgb = if k < 0.25 { mix(core, base, k / 0.25) } else { mix(base, ember, ((k - 0.25) / 0.55).min(1.0)) };
                    // Wide and bright at the base, thin tips at the top: the shape of a tongue of fire.
                    let r = p.size * if k < 0.08 { 0.7 + k * 3.75 } else { (1.0 - (k - 0.08) / 0.92).powf(0.6) };
                    let alpha = (1.0 - k).powf(0.8) * 0.6;
                    if r > min_r && alpha > 0.004 {
                        out.push(Draw::Blob { x: p.x, y: p.y, r, rgb, alpha, kind: 0 });
                        b.grow(p.x, p.y, r + 1.0);
                    }
                }
                TrailStyle::Smoke => {
                    let rgb = mix(base, [120.0, 120.0, 124.0], 0.45);
                    let r = p.size * (1.0 + k * 2.8);
                    let alpha = (std::f32::consts::PI * (k * 1.1).min(1.0)).sin() * 0.2;
                    if r > min_r && alpha > 0.004 {
                        out.push(Draw::Blob { x: p.x, y: p.y, r, rgb, alpha, kind: 1 });
                        b.grow(p.x, p.y, r + 1.0);
                    }
                }
                TrailStyle::Comet => {
                    let rgb = if k < 0.2 { mix(base, WHITE, 0.7) } else { base };
                    let r = p.size * (1.0 - k * 0.8);
                    let alpha = (1.0 - k) * 0.8;
                    if r > min_r && alpha > 0.004 {
                        out.push(Draw::Blob { x: p.x, y: p.y, r, rgb, alpha, kind: 2 });
                        b.grow(p.x, p.y, r + 1.0);
                    }
                }
                TrailStyle::Sparkle => {
                    let alpha = (1.0 - k) * (0.55 + 0.45 * (p.seed + p.age * 0.05).sin());
                    let s = p.size * (1.0 - k * 0.5);
                    if alpha > 0.0 {
                        out.push(Draw::Star { x: p.x, y: p.y, s, rgb: hsl(p.hue, 100.0, 48.0 + 10.0 * (1.0 - k)), alpha });
                        b.grow(p.x, p.y, s * 2.2);
                    }
                }
                TrailStyle::Confetti => {
                    let flip = (p.seed + p.age * 0.012).cos().abs();
                    let alpha = if k > 0.75 { (1.0 - k) / 0.25 } else { 1.0 };
                    out.push(Draw::Confetti {
                        x: p.x,
                        y: p.y,
                        angle: (p.seed + p.age * 0.006).to_degrees(),
                        w: p.size,
                        top: -p.size * 0.35 * flip,
                        h: p.size * 0.7 * flip.max(0.3),
                        rgb: hsl(p.hue, 90.0, 55.0),
                        alpha,
                    });
                    b.grow(p.x, p.y, p.size + 2.0);
                }
                TrailStyle::Bubbles => {
                    let pop = if k > 0.85 { (k - 0.85) / 0.15 } else { 0.0 };
                    let r = p.size * (1.0 + k * 0.4) * (1.0 + pop * 0.5);
                    let line = (r * 0.12).max(self.scale);
                    out.push(Draw::Bubble { x: p.x, y: p.y, r, base, alpha: (1.0 - pop) * 0.85, line });
                    b.grow(p.x, p.y, r + line + 2.0);
                }
                _ => {}
            }
        }
    }

    fn prepare_ribbon(&self, now: f64, out: &mut Vec<Draw>, b: &mut Bounds) {
        let pts = &self.points;
        if pts.len() <= 2 {
            return;
        }
        let o = &self.opts;
        let zs = o.size * self.scale;
        let base = rgbf(o.color);
        let rainbow = o.style == TrailStyle::Rainbow;
        let hue = |t: f64| ((t * 0.35) % 360.0) as f32;
        // A smooth ribbon: curves through the midpoints, so pieces meet without beads or gaps.
        let passes: &[(f32, u8)] = if rainbow { &[(1.0, 0)] } else { &[(2.4, 1), (1.0, 2), (0.35, 3)] };
        for &(wk, pass) in passes {
            for i in 1..pts.len() - 1 {
                let a = 1.0 - ((now - pts[i].t) / o.length as f64) as f32;
                if a <= 0.0 {
                    continue;
                }
                let m0 = ((pts[i - 1].x + pts[i].x) / 2.0, (pts[i - 1].y + pts[i].y) / 2.0);
                let m1 = ((pts[i].x + pts[i + 1].x) / 2.0, (pts[i].y + pts[i + 1].y) / 2.0);
                let width = (2.0 + a * 8.0) * zs * wk;
                let (rgb, alpha) = match pass {
                    0 => (hsl(hue(pts[i].t), 95.0, 52.0), a * 0.95),
                    1 => (base, a * 0.22),
                    2 => (base, a * 0.95),
                    _ => (mix(base, WHITE, 0.55), a),
                };
                out.push(Draw::Curve { m0, c: (pts[i].x, pts[i].y), m1, width, rgb, alpha });
                b.grow(pts[i].x, pts[i].y, width + 2.0);
            }
        }
        // Round off the head of the ribbon at the pointer.
        let h = pts[pts.len() - 1];
        let r = 5.0 * zs;
        let rgb = if rainbow { hsl(hue(h.t), 95.0, 52.0) } else { base };
        out.push(Draw::Dot { x: h.x, y: h.y, r, rgb, alpha: if rainbow { 1.0 } else { 0.95 } });
        b.grow(h.x, h.y, r + 2.0);
    }

    /// A flickering lightning bolt along the pointer's path.
    fn prepare_electric(&mut self, now: f64, out: &mut Vec<Draw>, b: &mut Bounds) {
        let n = self.points.len();
        if n < 2 {
            return;
        }
        let o = self.opts.clone();
        let zs = o.size * self.scale;
        // Use every few points and jitter them sideways, freshly each frame.
        let mut path: Vec<(f32, f32, f32)> = Vec::with_capacity(48);
        let step = (n / 40).max(1);
        for i in (0..n).step_by(step) {
            let p = self.points[i];
            let a = 1.0 - ((now - p.t) / o.length as f64) as f32;
            if a <= 0.0 {
                continue;
            }
            let j = if i == n - 1 { 0.0 } else { 7.0 } * zs * a;
            path.push((p.x + self.rng.range(-j, j), p.y + self.rng.range(-j, j), a));
        }
        let last = self.points[n - 1];
        path.push((last.x, last.y, 1.0));
        if path.len() < 2 {
            return;
        }
        let base = rgbf(o.color);
        for (w, rgb, k) in [(7.0, base, 0.18), (3.0, base, 0.85), (1.2, WHITE, 0.95)] {
            for i in 1..path.len() {
                out.push(Draw::Segment {
                    a: (path[i - 1].0, path[i - 1].1),
                    b: (path[i].0, path[i].1),
                    width: w * zs,
                    rgb,
                    alpha: k * path[i].2,
                });
            }
        }
        for p in &path {
            b.grow(p.0, p.1, 10.0 * zs);
        }
    }

    /// Draw what `prepare` worked out into `buf`: premultiplied BGRA rows of
    /// `stride` pixels, `h` rows, whose top-left pixel is screen point (ox, oy).
    /// The caller clears the area first.
    pub fn render(&mut self, buf: &mut [u8], stride: usize, h: usize, ox: i32, oy: i32) {
        if self.draws.is_empty() || stride == 0 || h == 0 {
            return;
        }
        let draws = std::mem::take(&mut self.draws);
        // Soft blobs first-hand (fast), everything else with tiny-skia.
        for d in &draws {
            if let Draw::Blob { x, y, r, rgb, alpha, kind } = *d {
                let ri = (r.round() as i32).clamp(1, MAX_BLOB);
                let mask = self.mask(kind, ri);
                blit(buf, stride, h, (x - ox as f32).round() as i32 - ri, (y - oy as f32).round() as i32 - ri, ri * 2, mask, rgb, alpha);
            }
        }
        if let Some(mut pm) = PixmapMut::from_bytes(&mut buf[..stride * h * 4], stride as u32, h as u32) {
            let t = Transform::from_translate(-ox as f32, -oy as f32);
            for d in &draws {
                paint(&mut pm, t, d, self.scale);
            }
        }
        self.draws = draws;
    }

    fn mask(&mut self, kind: usize, ri: i32) -> &[u8] {
        let list = &mut self.masks[kind];
        if list.len() <= ri as usize {
            list.resize_with(ri as usize + 1, || None);
        }
        list[ri as usize].get_or_insert_with(|| blob_mask(HARDNESS[kind], ri))
    }
}

/// A soft round blob of radius `ri` (CSS: radial gradient 1, 0.85 at `hard`, 0.25 at 60 %, 0 at the edge).
fn blob_mask(hard: f32, ri: i32) -> Box<[u8]> {
    let stops = [(0.0f32, 1.0f32), (hard, 0.85), (0.6, 0.25), (1.0, 0.0)];
    let d = (ri * 2) as usize;
    let r = ri as f32;
    let mut m = vec![0u8; d * d];
    for y in 0..d {
        for x in 0..d {
            let t = (x as f32 + 0.5 - r).hypot(y as f32 + 0.5 - r) / r;
            let mut v = 0.0;
            for w in stops.windows(2) {
                let ((t0, v0), (t1, v1)) = (w[0], w[1]);
                if t <= t1 {
                    v = if t1 > t0 { v0 + (v1 - v0) * ((t - t0) / (t1 - t0)).max(0.0) } else { v1 };
                    break;
                }
            }
            m[y * d + x] = (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        }
    }
    m.into_boxed_slice()
}

fn div255(x: u32) -> u32 {
    (x + 1 + (x >> 8)) >> 8
}

/// Paint a blob mask in one colour at (x0, y0) of the buffer, source-over.
#[allow(clippy::too_many_arguments)]
fn blit(buf: &mut [u8], stride: usize, h: usize, x0: i32, y0: i32, d: i32, mask: &[u8], rgb: [f32; 3], alpha: f32) {
    let aq = (alpha.clamp(0.0, 1.0) * 256.0) as u32;
    let [r, g, b] = [rgb[0].clamp(0.0, 255.0) as u32, rgb[1].clamp(0.0, 255.0) as u32, rgb[2].clamp(0.0, 255.0) as u32];
    let xs = x0.max(0);
    let xe = (x0 + d).min(stride as i32);
    for my in 0..d {
        let y = y0 + my;
        if y < 0 || y >= h as i32 {
            continue;
        }
        let row = &mask[(my * d) as usize..((my + 1) * d) as usize];
        let line = y as usize * stride;
        for x in xs..xe {
            let m = row[(x - x0) as usize] as u32;
            let a = (m * aq) >> 8;
            if a == 0 {
                continue;
            }
            let inv = 255 - a;
            let i = (line + x as usize) * 4;
            let px = &mut buf[i..i + 4];
            px[0] = div255(b * a + px[0] as u32 * inv) as u8;
            px[1] = div255(g * a + px[1] as u32 * inv) as u8;
            px[2] = div255(r * a + px[2] as u32 * inv) as u8;
            px[3] = (a + div255(px[3] as u32 * inv)).min(255) as u8;
        }
    }
}

/// A tiny-skia colour for BGRA output: red and blue swap places.
fn color(rgb: [f32; 3], alpha: f32) -> Color {
    let c = |v: f32| (v / 255.0).clamp(0.0, 1.0);
    Color::from_rgba(c(rgb[2]), c(rgb[1]), c(rgb[0]), alpha.clamp(0.0, 1.0)).unwrap_or(Color::TRANSPARENT)
}

fn solid(rgb: [f32; 3], alpha: f32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(color(rgb, alpha));
    p.anti_alias = true;
    p
}

fn circle(pm: &mut PixmapMut, t: Transform, x: f32, y: f32, r: f32, paint: &Paint) {
    if let Some(path) = PathBuilder::from_circle(x, y, r.max(0.1)) {
        pm.fill_path(&path, paint, FillRule::Winding, t, None);
    }
}

/// A four-point twinkle star.
fn star(pm: &mut PixmapMut, t: Transform, x: f32, y: f32, s: f32, paint: &Paint) {
    let i = s * 0.28;
    let mut pb = PathBuilder::new();
    pb.move_to(x, y - s * 2.0);
    pb.quad_to(x + i, y - i, x + s * 2.0, y);
    pb.quad_to(x + i, y + i, x, y + s * 2.0);
    pb.quad_to(x - i, y + i, x - s * 2.0, y);
    pb.quad_to(x - i, y - i, x, y - s * 2.0);
    pb.close();
    if let Some(path) = pb.finish() {
        pm.fill_path(&path, paint, FillRule::Winding, t, None);
    }
}

fn paint(pm: &mut PixmapMut, t: Transform, d: &Draw, scale: f32) {
    match *d {
        Draw::Blob { .. } => {}
        Draw::Star { x, y, s, rgb, alpha } => {
            star(pm, t, x, y, s, &solid(rgb, alpha));
            star(pm, t, x, y, s * 0.4, &solid(WHITE, 0.9 * alpha));
        }
        Draw::Confetti { x, y, angle, w, top, h, rgb, alpha } => {
            if let Some(rect) = Rect::from_xywh(-w / 2.0, top, w, h.max(0.5)) {
                pm.fill_rect(rect, &solid(rgb, alpha), t.pre_translate(x, y).pre_rotate(angle), None);
            }
        }
        Draw::Bubble { x, y, r, base, alpha, line } => {
            if let Some(path) = PathBuilder::from_circle(x, y, r.max(0.1)) {
                pm.fill_path(&path, &solid(base, 0.12 * alpha), FillRule::Winding, t, None);
                let stroke = Stroke { width: line, ..Default::default() };
                pm.stroke_path(&path, &solid(mix(base, WHITE, 0.3), alpha), &stroke, t, None);
            }
            circle(pm, t, x - r * 0.35, y - r * 0.35, r * 0.2, &solid(WHITE, 0.8 * alpha));
        }
        Draw::Curve { m0, c, m1, width, rgb, alpha } => {
            let mut pb = PathBuilder::new();
            pb.move_to(m0.0, m0.1);
            pb.quad_to(c.0, c.1, m1.0, m1.1);
            if let Some(path) = pb.finish() {
                let stroke = Stroke { width, line_cap: LineCap::Butt, ..Default::default() };
                pm.stroke_path(&path, &solid(rgb, alpha), &stroke, t, None);
            }
        }
        Draw::Segment { a, b, width, rgb, alpha } => {
            let mut pb = PathBuilder::new();
            pb.move_to(a.0, a.1);
            pb.line_to(b.0, b.1);
            if let Some(path) = pb.finish() {
                let stroke = Stroke { width: width.max(0.5 * scale), line_cap: LineCap::Round, line_join: LineJoin::Miter, ..Default::default() };
                pm.stroke_path(&path, &solid(rgb, alpha), &stroke, t, None);
            }
        }
        Draw::Dot { x, y, r, rgb, alpha } => circle(pm, t, x, y, r, &solid(rgb, alpha)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts(style: TrailStyle, idle: bool) -> TrailOptions {
        TrailOptions { style, color: [255, 122, 24], size: 1.0, length: 650.0, idle }
    }

    /// Move along a line for `ms`, one step per 16 ms frame.
    fn swipe(t: &mut Trail, from: f64, ms: f64) -> f64 {
        let mut now = from;
        while now < from + ms {
            t.move_to(400.0 + (now - from) as f32 * 0.8, 300.0, now, 1.25);
            t.step(now);
            now += 16.0;
        }
        now
    }

    fn painted(t: &mut Trail, now: f64) -> (Option<[i32; 4]>, u64) {
        let b = t.prepare(now);
        let Some([l, tp, r, bt]) = b else { return (None, 0) };
        let (w, h) = ((r - l) as usize, (bt - tp) as usize);
        let mut buf = vec![0u8; w * h * 4];
        t.render(&mut buf, w, h, l, tp);
        (b, buf.chunks(4).map(|p| p[3] as u64).sum())
    }

    #[test]
    fn every_style_draws_while_moving() {
        for style in [
            TrailStyle::Flame,
            TrailStyle::Smoke,
            TrailStyle::Comet,
            TrailStyle::Sparkle,
            TrailStyle::Bubbles,
            TrailStyle::Confetti,
            TrailStyle::Rainbow,
            TrailStyle::Line,
            TrailStyle::Electric,
        ] {
            let mut t = Trail::new(opts(style, false), 7);
            let now = swipe(&mut t, 1000.0, 300.0);
            let (b, ink) = painted(&mut t, now);
            let [l, _, r, _] = b.unwrap_or_else(|| panic!("{style:?} drew nothing"));
            assert!(ink > 0, "{style:?} left no pixels");
            assert!(l < 640 && r > 400, "{style:?} box {l}..{r} misses the path");
        }
    }

    #[test]
    fn keep_alive_burns_on_and_stopping_fades_out() {
        let mut alive = Trail::new(opts(TrailStyle::Flame, true), 3);
        let mut calm = Trail::new(opts(TrailStyle::Flame, false), 3);
        let mut now = swipe(&mut alive, 0.0, 200.0);
        swipe(&mut calm, 0.0, 200.0);
        for _ in 0..200 {
            now += 16.0;
            alive.step(now);
            calm.step(now);
        }
        assert!(alive.busy() && !alive.parts.is_empty(), "flame keeps burning at rest");
        assert!(!calm.busy(), "without keep-alive the trail ends");
        assert!(calm.prepare(now).is_none());
    }

    #[test]
    fn a_jump_across_screens_leaves_no_streak() {
        let mut t = Trail::new(opts(TrailStyle::Comet, false), 5);
        t.move_to(10.0, 10.0, 0.0, 1.0);
        t.move_to(2000.0, 10.0, 16.0, 1.0);
        assert!(t.parts.is_empty());
    }

    #[test]
    fn changing_style_starts_fresh() {
        let mut t = Trail::new(opts(TrailStyle::Flame, false), 9);
        swipe(&mut t, 0.0, 100.0);
        assert!(!t.parts.is_empty());
        t.set_options(opts(TrailStyle::Line, false));
        assert!(t.parts.is_empty() && t.points.is_empty());
    }

    #[test]
    fn particles_are_capped() {
        let mut t = Trail::new(opts(TrailStyle::Flame, true), 11);
        let mut now = 0.0;
        for i in 0..400 {
            t.move_to((i % 2) as f32 * 500.0 + 100.0, 100.0, now, 1.0);
            now += 1.0;
        }
        assert!(t.parts.len() <= MAX_PARTICLES);
    }

    #[test]
    fn colours_convert_like_css() {
        let red = hsl(0.0, 100.0, 50.0);
        assert!((red[0] - 255.0).abs() < 0.5 && red[1].abs() < 0.5 && red[2].abs() < 0.5);
        assert!((hue_of([0, 0, 255]) - 240.0).abs() < 0.01);
        let m = blob_mask(0.18, 8);
        assert_eq!(m.len(), 256);
        assert!(m[8 * 16 + 8] > 200 && m[0] == 0);
    }
}
