//! Pixel-exact drawings of the highlight, the click rings and the spotlight
//! hole. Every pixel is worked out from its distance to the shape's edge, so
//! edges stay smooth at any size and screen scale. The look matches the
//! earlier CSS version (same sizes, borders, glows and timings).
//!
//! Output pixels are premultiplied BGRA packed as 0xAARRGGBB, the format a
//! Windows layered window takes.

use super::{cubic_bezier, Halo, HaloShape, Rgb, Spot};

pub struct Image {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
}

/// One pixel being built up, premultiplied, 0..1.
#[derive(Clone, Copy, Default)]
struct Px {
    r: f32,
    g: f32,
    b: f32,
    a: f32,
}

impl Px {
    /// Paint `c` with coverage `alpha` over what is there ("source-over").
    fn over(&mut self, c: Rgb, alpha: f32) {
        let a = alpha.clamp(0.0, 1.0);
        if a <= 0.0 {
            return;
        }
        let k = 1.0 - a;
        self.r = c[0] as f32 / 255.0 * a + self.r * k;
        self.g = c[1] as f32 / 255.0 * a + self.g * k;
        self.b = c[2] as f32 / 255.0 * a + self.b * k;
        self.a = a + self.a * k;
    }
    fn pack(self) -> u32 {
        let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
        (q(self.a) << 24) | (q(self.r) << 16) | (q(self.g) << 8) | q(self.b)
    }
}

/// How much of a pixel lies inside a shape, from its signed distance to the edge.
fn inside(sd: f32) -> f32 {
    (0.5 - sd).clamp(0.0, 1.0)
}

/// Complementary error function (Abramowitz and Stegun 7.1.26, error < 1.5e-7).
fn erfc(x: f32) -> f32 {
    let z = x.abs();
    let t = 1.0 / (1.0 + 0.327_591_1 * z);
    let poly = t * (0.254_829_6 + t * (-0.284_496_74 + t * (1.421_413_7 + t * (-1.453_152_1 + t * 1.061_405_4))));
    let r = poly * (-z * z).exp();
    if x >= 0.0 {
        r
    } else {
        2.0 - r
    }
}

/// Strength of a blurred shadow `d` pixels outside a shape's edge (CSS box-shadow blur = 2 sigma).
fn shadow(d: f32, sigma: f32) -> f32 {
    0.5 * erfc(d / (sigma * std::f32::consts::SQRT_2))
}

/// Signed distance to a rounded square of half-width `half` and corner radius `corner`.
fn round_box(dx: f32, dy: f32, half: f32, corner: f32) -> f32 {
    let corner = corner.min(half);
    let qx = dx.abs() - half + corner;
    let qy = dy.abs() - half + corner;
    let outside = qx.max(0.0).hypot(qy.max(0.0));
    outside + qx.max(qy).min(0.0) - corner
}

/// Distance from a point to a line segment.
fn segment(px: f32, py: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (vx, vy) = (b.0 - a.0, b.1 - a.1);
    let len2 = vx * vx + vy * vy;
    let t = if len2 > 0.0 { (((px - a.0) * vx + (py - a.1) * vy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    (px - a.0 - vx * t).hypot(py - a.1 - vy * t)
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn image(half: i32, mut f: impl FnMut(f32, f32) -> Px) -> Image {
    let n = half * 2;
    let c = half as f32;
    let mut px = Vec::with_capacity((n * n) as usize);
    for y in 0..n {
        for x in 0..n {
            px.push(f(x as f32 + 0.5 - c, y as f32 + 0.5 - c).pack());
        }
    }
    Image { w: n, h: n, px }
}

/// The ticks of the "target" highlight, in its 100 x 100 drawing box.
const TICKS: [((f32, f32), (f32, f32)); 4] = [
    ((50.0, 2.0), (50.0, 24.0)),
    ((50.0, 76.0), (50.0, 98.0)),
    ((2.0, 50.0), (24.0, 50.0)),
    ((76.0, 50.0), (98.0, 50.0)),
];

/// Does this highlight change over time (and so need redrawing every frame)?
pub fn halo_animates(h: &Halo) -> bool {
    h.shape == HaloShape::Pulse
}

/// The highlight around the pointer, centred in a square image.
/// `scale` is the screen scale (1.25 at 125 %), `t` the time in seconds (for the pulse).
pub fn halo(h: &Halo, scale: f32, t: f32) -> Image {
    use HaloShape::*;
    let s = scale.max(0.5);
    let size = if h.shape == Dot { (h.size * 0.3).max(10.0) } else { h.size } * s;
    let rr = size / 2.0;
    let ring_like = matches!(h.shape, Ring | Pulse | Target);
    let rw = match h.shape {
        Glow => 0.0,
        Dot => 2.0 * s,
        _ => h.ring * s,
    }
    .min(rr);
    let (blur, shadow_rgb, shadow_a) = if ring_like {
        (12.0 * s, h.color, 0.6)
    } else if h.shape == Dot {
        (6.0 * s, [0, 0, 0], 0.45)
    } else {
        (0.0, h.color, 0.0)
    };
    let sigma = blur / 2.0;
    // Pulse: a second ring keeps rippling out (CSS: scale 1 -> 1.75, 1.25 s, ease-out).
    let pulse = (h.shape == Pulse).then(|| {
        let e = cubic_bezier(0.0, 0.0, 0.58, 1.0, (t % 1.25) / 1.25);
        (1.0 + 0.75 * e, 0.85 * (1.0 - e))
    });
    let extent = if pulse.is_some() { rr * 1.75 } else { rr };
    let half = (extent + blur * 1.5 + 2.0).ceil() as i32;
    let op = h.opacity.clamp(0.0, 1.0);
    let fill_a = match h.shape {
        Circle | Square => op,
        Dot => op.max(0.8),
        _ => 0.0,
    };
    let (border_rgb, border_a) = if ring_like {
        (h.color, 1.0)
    } else if h.shape == Dot {
        ([255, 255, 255], 1.0)
    } else {
        (h.color, (op + 0.35).min(1.0))
    };
    let corner = 0.22 * size;
    let glow_r = std::f32::consts::FRAC_1_SQRT_2 * size;
    // Target: drawn in a 100 x 100 box filling the inside of the ring.
    let k = ((size - 2.0 * rw) / 100.0).max(0.01);
    let tick_w = (h.ring / h.size.max(16.0) * 100.0).max(3.0);

    image(half, |dx, dy| {
        let mut p = Px::default();
        let dist = dx.hypot(dy);
        let sd = if h.shape == Square { round_box(dx, dy, rr, corner) } else { dist - rr };
        if sigma > 0.0 && sd > -0.5 {
            p.over(shadow_rgb, shadow_a * shadow(sd, sigma) * (sd + 0.5).clamp(0.0, 1.0));
        }
        let cov = inside(sd);
        if h.shape == Glow {
            let t = dist / glow_r;
            let a = if t < 0.38 {
                op - op * 0.55 * t / 0.38
            } else if t < 0.70 {
                op * 0.45 * (1.0 - (t - 0.38) / 0.32)
            } else {
                0.0
            };
            p.over(h.color, a * cov);
        } else if fill_a > 0.0 {
            p.over(h.color, fill_a * cov);
        }
        if rw > 0.0 {
            p.over(border_rgb, border_a * (cov - inside(sd + rw)));
        }
        if h.shape == Target {
            let (vx, vy) = (dx / k + 50.0, dy / k + 50.0);
            for (a, b) in TICKS {
                p.over(h.color, inside((segment(vx, vy, a, b) - tick_w / 2.0) * k));
            }
            p.over(h.color, inside(((vx - 50.0).hypot(vy - 50.0) - 4.0) * k));
        }
        if let Some((sc, o)) = pulse {
            let sdp = dist - rr * sc;
            p.over(h.color, o * (inside(sdp) - inside(sdp + rw * sc)));
        }
        p
    })
}

/// How long a click ring lasts, in ms.
pub const RING_MS: f32 = 520.0;

/// A click ring `t` ms after the click (CSS: scale 0.25 -> 1.35, fading out),
/// or `None` once it is over. The image size stays the same for the whole ring.
pub fn click_ring(color: Rgb, size: f32, scale: f32, t: f32) -> Option<Image> {
    if !(0.0..RING_MS).contains(&t) {
        return None;
    }
    let s = scale.max(0.5);
    let e = cubic_bezier(0.2, 0.7, 0.3, 1.0, t / RING_MS);
    let sc = 0.25 + 1.1 * e;
    let o = 1.0 - e;
    let size = size * s;
    let half = (size / 2.0 * 1.35 + 10.0 * s * 1.35 * 1.5 + 2.0).ceil() as i32;
    let rr = size / 2.0 * sc;
    let bw = 4.0 * s * sc;
    let sigma = 10.0 * s * sc / 2.0;
    Some(image(half, |dx, dy| {
        let mut p = Px::default();
        let sd = dx.hypot(dy) - rr;
        if sd > -0.5 {
            p.over(color, 0.7 * o * shadow(sd, sigma) * (sd + 0.5).clamp(0.0, 1.0));
        }
        p.over(color, o * (inside(sd) - inside(sd + bw)));
        p
    }))
}

/// The see-through middle of the spotlight: a square image, dim in the
/// corners, clear in the middle. Also returns the dim alpha (0..255) that the
/// four plain rectangles around it must use so the edges meet without a seam.
pub fn spot_hole(sp: &Spot, scale: f32) -> (Image, u8) {
    let s = scale.max(0.5);
    let r = (sp.radius * s).round().max(4.0);
    let half = r as i32;
    let a8 = (sp.dim.clamp(0.0, 1.0) * 255.0).round();
    let soft = 0.45 * r;
    let corner = 18.0 * s;
    let premul = |c: u8, a: f32| ((c as f32 * a + 127.0) / 255.0).floor() as u32;
    let mut img = image(half, |_, _| Px::default());
    let c = half as f32;
    for y in 0..img.h {
        for x in 0..img.w {
            let dx = x as f32 + 0.5 - c;
            let dy = y as f32 + 0.5 - c;
            let sd = if sp.round { dx.hypot(dy) - r } else { round_box(dx, dy, r, corner) };
            let f = if sp.soft { smoothstep(-soft, 0.0, sd) } else { (sd + 0.5).clamp(0.0, 1.0) };
            let a = (a8 * f).round();
            img.px[(y * img.w + x) as usize] =
                ((a as u32) << 24) | (premul(sp.color[0], a) << 16) | (premul(sp.color[1], a) << 8) | premul(sp.color[2], a);
        }
    }
    (img, a8 as u8)
}

/// Thickness of the crosshair lines in screen pixels: whole pixels only, so they stay crisp.
pub fn cross_width(scale: f32) -> i32 {
    ((2.0 * scale).round() as i32).max(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha(img: &Image, x: i32, y: i32) -> u32 {
        img.px[(y * img.w + x) as usize] >> 24
    }

    fn halo_of(shape: HaloShape) -> Halo {
        Halo { shape, size: 64.0, color: [255, 214, 10], opacity: 0.4, ring: 3.0 }
    }

    #[test]
    fn circle_highlight_is_filled_with_a_brighter_border() {
        let img = halo(&halo_of(HaloShape::Circle), 1.0, 0.0);
        let c = img.w / 2;
        let centre = alpha(&img, c, c);
        assert!((95..=110).contains(&centre), "fill alpha {centre}");
        // on the border (radius 32 minus about 1.5)
        assert!(alpha(&img, c + 30, c) > 170);
        // outside: nothing
        assert_eq!(alpha(&img, 0, 0), 0);
        // premultiplied: no channel above alpha
        for p in &img.px {
            let a = p >> 24;
            assert!((p >> 16 & 255) <= a && (p >> 8 & 255) <= a && (p & 255) <= a);
        }
    }

    #[test]
    fn ring_is_clear_inside_and_glows_outside() {
        let img = halo(&halo_of(HaloShape::Ring), 1.0, 0.0);
        let c = img.w / 2;
        assert_eq!(alpha(&img, c, c), 0);
        assert!(alpha(&img, c + 30, c) > 240);
        let glow = alpha(&img, c + 38, c);
        assert!(glow > 20 && glow < 160, "glow {glow}");
    }

    #[test]
    fn sizes_follow_the_screen_scale() {
        let a = halo(&halo_of(HaloShape::Circle), 1.0, 0.0);
        let b = halo(&halo_of(HaloShape::Circle), 2.0, 0.0);
        assert!(b.w >= a.w * 2 - 4 && b.w <= a.w * 2 + 4);
        let p = halo(&halo_of(HaloShape::Pulse), 1.0, 0.0);
        assert!(p.w > a.w, "pulse needs room to ripple out");
    }

    #[test]
    fn click_rings_grow_fade_and_end() {
        let early = click_ring([255, 0, 0], 57.6, 1.0, 10.0).unwrap();
        let late = click_ring([255, 0, 0], 57.6, 1.0, 400.0).unwrap();
        assert_eq!(early.w, late.w);
        let max = |i: &Image| i.px.iter().map(|p| p >> 24).max().unwrap();
        assert!(max(&early) > max(&late));
        assert!(click_ring([255, 0, 0], 57.6, 1.0, RING_MS).is_none());
    }

    #[test]
    fn spotlight_hole_meets_the_dim_area_exactly() {
        let sp = Spot { round: true, radius: 100.0, dim: 0.7, color: [0, 0, 0], soft: true };
        let (img, a8) = spot_hole(&sp, 1.0);
        assert_eq!(a8, 179);
        assert_eq!(img.w, 200);
        assert_eq!(alpha(&img, 100, 100), 0, "clear in the middle");
        assert_eq!(alpha(&img, 0, 0), 179, "corners as dim as the rest of the screen");
        let hard = spot_hole(&Spot { soft: false, round: false, ..sp }, 1.0).0;
        assert_eq!(alpha(&hard, 100, 100), 0);
        assert_eq!(alpha(&hard, 0, 100), 0, "square hole reaches the side");
    }

    #[test]
    fn crosshair_lines_are_whole_pixels() {
        assert_eq!(cross_width(1.0), 2);
        assert_eq!(cross_width(1.25), 3);
        assert_eq!(cross_width(2.0), 4);
    }
}
