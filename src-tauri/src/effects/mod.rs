//! Pointer effects: the highlight around the pointer, click rings, the
//! spotlight, the crosshair and the mouse trail.
//!
//! They are drawn natively into small see-through windows that follow the
//! mouse (see `win::fx`). A full-screen web overlay had to repaint the whole
//! screen for every pointer move, which made whole computers slow during video
//! calls. This module holds the parts that do not depend on the operating
//! system: the settings, the shapes and the trail.

pub mod shapes;
pub mod trail;

use crate::settings::Settings;

pub type Rgb = [u8; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HaloShape {
    Circle,
    Ring,
    Square,
    Glow,
    Pulse,
    Target,
    Dot,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Halo {
    pub shape: HaloShape,
    /// Logical (96-dpi) pixels.
    pub size: f32,
    pub color: Rgb,
    pub opacity: f32,
    pub ring: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClickRings {
    /// Left, right and middle button.
    pub colors: [Rgb; 3],
    /// Logical pixels.
    pub size: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub round: bool,
    /// Logical pixels.
    pub radius: f32,
    pub dim: f32,
    pub color: Rgb,
    pub soft: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrailStyle {
    Flame,
    Smoke,
    Comet,
    Sparkle,
    Bubbles,
    Confetti,
    Rainbow,
    Line,
    Electric,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrailOptions {
    pub style: TrailStyle,
    pub color: Rgb,
    /// Size multiplier, 1 = normal.
    pub size: f32,
    /// How long the trail lasts, in ms.
    pub length: f32,
    /// Keep the effect alive (burning, rising, circling) while the pointer rests.
    pub idle: bool,
}

/// Everything the effect windows need to know, taken from the settings.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct FxConfig {
    pub halo: Option<Halo>,
    pub clicks: Option<ClickRings>,
    pub spot: Option<Spot>,
    pub cross: Option<Rgb>,
    pub trail: Option<TrailOptions>,
}

impl FxConfig {
    pub fn from_settings(s: &Settings) -> Self {
        let h = &s.highlight;
        let halo = h.enabled.then(|| Halo {
            shape: match h.shape.as_str() {
                "ring" => HaloShape::Ring,
                "square" => HaloShape::Square,
                "glow" => HaloShape::Glow,
                "pulse" => HaloShape::Pulse,
                "target" => HaloShape::Target,
                "dot" => HaloShape::Dot,
                _ => HaloShape::Circle,
            },
            size: h.size as f32,
            color: parse_hex(&h.color),
            opacity: h.opacity as f32,
            ring: h.ring_width as f32,
        });
        let clicks = (h.enabled && h.clicks).then(|| ClickRings {
            colors: [parse_hex(&h.left_color), parse_hex(&h.right_color), parse_hex(&h.middle_color)],
            size: (h.size as f32 * 0.9).max(40.0),
        });
        let sp = &s.spotlight;
        let spot = sp.enabled.then(|| Spot {
            round: sp.shape != "square",
            radius: sp.radius as f32,
            dim: sp.dim as f32,
            color: parse_hex(&sp.color),
            soft: sp.soft,
        });
        let ex = &s.extras;
        let cross = ex.crosshair.then(|| parse_hex(&ex.crosshair_color));
        let trail = ex.trail.then(|| TrailOptions {
            style: match ex.trail_style.as_str() {
                "smoke" => TrailStyle::Smoke,
                "comet" => TrailStyle::Comet,
                "sparkle" => TrailStyle::Sparkle,
                "bubbles" => TrailStyle::Bubbles,
                "confetti" => TrailStyle::Confetti,
                "rainbow" => TrailStyle::Rainbow,
                "line" => TrailStyle::Line,
                "electric" => TrailStyle::Electric,
                _ => TrailStyle::Flame,
            },
            color: parse_hex(&ex.trail_color),
            size: ex.trail_size as f32,
            length: ex.trail_length as f32,
            idle: ex.trail_idle,
        });
        FxConfig { halo, clicks, spot, cross, trail }
    }

    /// Does any effect need the effect windows?
    pub fn any(&self) -> bool {
        self.halo.is_some() || self.clicks.is_some() || self.spot.is_some() || self.cross.is_some() || self.trail.is_some()
    }
}

/// "#rrggbb" or "#rgb" to RGB (orange when it cannot be read).
pub fn parse_hex(hex: &str) -> Rgb {
    let h = hex.trim().trim_start_matches('#');
    let h: String = if h.len() == 3 { h.chars().flat_map(|c| [c, c]).collect() } else { h.chars().take(6).collect() };
    match u32::from_str_radix(&h, 16) {
        Ok(v) if h.len() == 6 => [(v >> 16) as u8, (v >> 8) as u8, v as u8],
        _ => [255, 122, 24],
    }
}

/// CSS `cubic-bezier(x1, y1, x2, y2)` timing: the eased progress at time `t` (0..1).
pub fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let bez = |a: f32, b: f32, u: f32| {
        let v = 1.0 - u;
        3.0 * v * v * u * a + 3.0 * v * u * u * b + u * u * u
    };
    // Solve x(u) = t by bisection (monotonic for 0 <= x1, x2 <= 1).
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..24 {
        let mid = (lo + hi) / 2.0;
        if bez(x1, x2, mid) < t {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    bez(y1, y2, (lo + hi) / 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_colours_are_read() {
        assert_eq!(parse_hex("#ff7a18"), [255, 122, 24]);
        assert_eq!(parse_hex("#fff"), [255, 255, 255]);
        assert_eq!(parse_hex("0a84ff"), [10, 132, 255]);
        assert_eq!(parse_hex("nonsense"), [255, 122, 24]);
    }

    #[test]
    fn easing_matches_css_end_points() {
        assert!(cubic_bezier(0.0, 0.0, 0.58, 1.0, 0.0).abs() < 1e-4);
        assert!((cubic_bezier(0.0, 0.0, 0.58, 1.0, 1.0) - 1.0).abs() < 1e-4);
        // ease-out is ahead of linear in the middle
        assert!(cubic_bezier(0.0, 0.0, 0.58, 1.0, 0.5) > 0.6);
        // linear stays linear
        assert!((cubic_bezier(0.25, 0.25, 0.75, 0.75, 0.3) - 0.3).abs() < 1e-3);
    }

    #[test]
    fn settings_map_to_effects() {
        let mut s = Settings::default();
        assert!(!FxConfig::from_settings(&s).any());
        s.highlight.enabled = true;
        s.highlight.shape = "pulse".into();
        s.extras.trail = true;
        s.extras.trail_style = "electric".into();
        let c = FxConfig::from_settings(&s);
        assert_eq!(c.halo.as_ref().map(|h| h.shape), Some(HaloShape::Pulse));
        assert!(c.clicks.is_some());
        assert_eq!(c.trail.as_ref().map(|t| t.style), Some(TrailStyle::Electric));
        assert!(c.spot.is_none() && c.cross.is_none());
    }
}
