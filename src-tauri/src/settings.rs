//! User settings: one JSON file in the app's config folder, nothing else.
//! Every field has a default, so old or partial files keep working, and
//! every value is clamped to a safe range after loading or patching.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub highlight: Highlight,
    pub spotlight: Spotlight,
    pub magnifier: Magnifier,
    pub keystrokes: Keystrokes,
    pub extras: Extras,
    pub pen: Pen,
    pub board: Board,
    pub timer: TimerSettings,
    pub shortcuts: Shortcuts,
    pub general: General,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Highlight {
    pub enabled: bool,
    /// circle | ring | square
    pub shape: String,
    pub size: f64,
    pub color: String,
    pub opacity: f64,
    pub ring_width: f64,
    pub clicks: bool,
    pub left_color: String,
    pub right_color: String,
    pub middle_color: String,
}

impl Default for Highlight {
    fn default() -> Self {
        Highlight {
            enabled: false,
            shape: "circle".into(),
            size: 64.0,
            color: "#ffd60a".into(),
            opacity: 0.4,
            ring_width: 3.0,
            clicks: true,
            left_color: "#ff453a".into(),
            right_color: "#0a84ff".into(),
            middle_color: "#30d158".into(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Spotlight {
    pub enabled: bool,
    /// circle | square
    pub shape: String,
    pub radius: f64,
    pub dim: f64,
    pub color: String,
    pub soft: bool,
}

impl Default for Spotlight {
    fn default() -> Self {
        Spotlight { enabled: false, shape: "circle".into(), radius: 170.0, dim: 0.7, color: "#000000".into(), soft: true }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Magnifier {
    pub enabled: bool,
    pub zoom: f64,
    pub width: f64,
    pub height: f64,
    pub round: bool,
    pub border_color: String,
    pub border_width: f64,
}

impl Default for Magnifier {
    fn default() -> Self {
        Magnifier {
            enabled: false,
            zoom: 2.0,
            width: 460.0,
            height: 290.0,
            round: false,
            border_color: "#0a84ff".into(),
            border_width: 3.0,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Keystrokes {
    pub enabled: bool,
    /// all | shortcuts
    pub mode: String,
    /// bottom | top | bottom-left | bottom-right
    pub position: String,
    pub size: f64,
    pub duration_ms: f64,
    /// dark | light | accent
    pub style: String,
}

impl Default for Keystrokes {
    fn default() -> Self {
        Keystrokes {
            enabled: false,
            mode: "all".into(),
            position: "bottom".into(),
            size: 30.0,
            duration_ms: 1800.0,
            style: "dark".into(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Extras {
    pub trail: bool,
    /// flame | smoke | comet | sparkle | bubbles | confetti | rainbow | line | electric
    pub trail_style: String,
    pub trail_color: String,
    /// Size multiplier for the trail (1 = normal).
    pub trail_size: f64,
    /// How long the trail lasts, in milliseconds.
    pub trail_length: f64,
    /// Keep the trail alive (burning, rising, circling) while the mouse rests.
    pub trail_idle: bool,
    pub crosshair: bool,
    pub crosshair_color: String,
    pub clock: bool,
    /// top-left | top-right | bottom-left | bottom-right
    pub clock_position: String,
}

impl Default for Extras {
    fn default() -> Self {
        Extras {
            trail: false,
            trail_style: "flame".into(),
            trail_color: "#ff7a18".into(),
            trail_size: 1.0,
            trail_length: 650.0,
            trail_idle: true,
            crosshair: false,
            crosshair_color: "#ff453a".into(),
            clock: false,
            clock_position: "top-right".into(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Pen {
    pub tool: String,
    pub color: String,
    pub width: f64,
    pub font_size: f64,
    /// none | tint | solid
    pub fill: String,
    pub dashed: bool,
    /// Rounded corners for rectangles, triangles, diamonds, hexagons and callouts.
    pub rounded: bool,
    /// Size of rounded corners in pixels (used when `rounded` is on).
    pub corner_radius: f64,
    /// Pen smoothing 0 (raw) .. 1 (very smooth).
    pub smoothing: f64,
    pub fade_seconds: f64,
    /// check | cross | star | question | exclaim | heart
    pub stamp: String,
    pub palette: Vec<String>,
    pub laser_color: String,
    /// Numbered markers: circle | square | pin | outline | badge
    pub marker_style: String,
    /// 123 | ABC | abc | roman
    pub marker_format: String,
    /// Each new number takes the next colour of the palette.
    pub marker_auto_color: bool,
    /// The first number on an empty screen or page.
    pub marker_start: f64,
}

pub const TOOLS: &[&str] = &[
    "pen", "highlighter", "line", "arrow", "double-arrow", "rect", "ellipse", "circle", "triangle", "diamond", "star",
    "hexagon", "callout", "text", "marker", "stamp", "laser", "eraser", "select",
];

impl Default for Pen {
    fn default() -> Self {
        Pen {
            tool: "pen".into(),
            color: "#ff453a".into(),
            width: 4.0,
            font_size: 34.0,
            fill: "none".into(),
            dashed: false,
            rounded: false,
            corner_radius: 16.0,
            smoothing: 0.5,
            fade_seconds: 0.0,
            stamp: "check".into(),
            palette: vec![
                "#ff453a".into(),
                "#ff9f0a".into(),
                "#ffd60a".into(),
                "#30d158".into(),
                "#0a84ff".into(),
                "#bf5af2".into(),
                "#ffffff".into(),
                "#111111".into(),
            ],
            laser_color: "#ff2d2d".into(),
            marker_style: "circle".into(),
            marker_format: "123".into(),
            marker_auto_color: false,
            marker_start: 1.0,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Board {
    /// plain | grid | lines | dots
    pub pattern: String,
    pub white_color: String,
    pub black_color: String,
}

impl Default for Board {
    fn default() -> Self {
        Board { pattern: "plain".into(), white_color: "#fbfbf7".into(), black_color: "#1c2320".into() }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct TimerSettings {
    pub minutes: f64,
    /// top-left | top-right | bottom-left | bottom-right | center
    pub position: String,
    pub sound: bool,
    pub size: f64,
}

impl Default for TimerSettings {
    fn default() -> Self {
        TimerSettings { minutes: 5.0, position: "top-right".into(), sound: true, size: 44.0 }
    }
}

/// Global shortcuts, one per action. An empty string means "no shortcut".
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Shortcuts {
    pub draw: String,
    pub highlight: String,
    pub spotlight: String,
    pub magnifier: String,
    pub keystrokes: String,
    pub laser: String,
    pub whiteboard: String,
    pub blackboard: String,
    pub freeze: String,
    pub clear: String,
    pub hide: String,
    pub toolbar: String,
    pub screenshot: String,
    pub timer: String,
}

impl Default for Shortcuts {
    fn default() -> Self {
        Shortcuts {
            draw: "Ctrl+Shift+1".into(),
            highlight: "Ctrl+Shift+2".into(),
            spotlight: "Ctrl+Shift+3".into(),
            magnifier: "Ctrl+Shift+4".into(),
            keystrokes: "Ctrl+Shift+5".into(),
            laser: "Ctrl+Shift+6".into(),
            whiteboard: "Ctrl+Shift+7".into(),
            blackboard: "Ctrl+Shift+8".into(),
            freeze: "Ctrl+Shift+9".into(),
            clear: "Ctrl+Shift+0".into(),
            hide: String::new(),
            toolbar: "Ctrl+Shift+F12".into(),
            screenshot: String::new(),
            timer: String::new(),
        }
    }
}

impl Shortcuts {
    /// (action name, accelerator) pairs.
    pub fn pairs(&self) -> Vec<(&'static str, String)> {
        vec![
            ("draw", self.draw.clone()),
            ("highlight", self.highlight.clone()),
            ("spotlight", self.spotlight.clone()),
            ("magnifier", self.magnifier.clone()),
            ("keystrokes", self.keystrokes.clone()),
            ("laser", self.laser.clone()),
            ("whiteboard", self.whiteboard.clone()),
            ("blackboard", self.blackboard.clone()),
            ("freeze", self.freeze.clone()),
            ("clear", self.clear.clone()),
            ("hide", self.hide.clone()),
            ("toolbar", self.toolbar.clone()),
            ("screenshot", self.screenshot.clone()),
            ("timer", self.timer.clone()),
        ]
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct General {
    pub autostart: bool,
    pub show_toolbar_on_start: bool,
    pub save_folder: String,
    pub copy_after_save: bool,
    pub clear_on_exit_draw: bool,
    pub compact_toolbar: bool,
    /// Where the toolbar was last left (physical pixels, top-left corner).
    pub toolbar_pos: Option<[i32; 2]>,
}

impl Default for General {
    fn default() -> Self {
        General {
            autostart: false,
            show_toolbar_on_start: true,
            save_folder: String::new(),
            copy_after_save: false,
            clear_on_exit_draw: false,
            compact_toolbar: false,
            toolbar_pos: None,
        }
    }
}

fn clamp(v: &mut f64, lo: f64, hi: f64, fallback: f64) {
    if !v.is_finite() {
        *v = fallback;
    }
    *v = v.clamp(lo, hi);
}

pub const TRAIL_STYLES: &[&str] =
    &["flame", "smoke", "comet", "sparkle", "bubbles", "confetti", "rainbow", "line", "electric"];
pub const HIGHLIGHT_SHAPES: &[&str] = &["circle", "ring", "square", "glow", "pulse", "target", "dot"];

fn one_of(v: &mut String, allowed: &[&str], fallback: &str) {
    if !allowed.contains(&v.as_str()) {
        *v = fallback.to_string();
    }
}

/// Accept #rgb, #rrggbb and #rrggbbaa only; anything else becomes the fallback.
pub fn is_hex_color(s: &str) -> bool {
    let Some(hex) = s.strip_prefix('#') else { return false };
    matches!(hex.len(), 3 | 6 | 8) && hex.chars().all(|c| c.is_ascii_hexdigit())
}

fn color(v: &mut String, fallback: &str) {
    if !is_hex_color(v) {
        *v = fallback.to_string();
    }
}

impl Settings {
    /// Bring every value into its allowed range.
    pub fn sanitize(&mut self) {
        let d = Settings::default();
        let h = &mut self.highlight;
        one_of(&mut h.shape, HIGHLIGHT_SHAPES, "circle");
        clamp(&mut h.size, 16.0, 300.0, 64.0);
        clamp(&mut h.opacity, 0.05, 1.0, 0.4);
        clamp(&mut h.ring_width, 1.0, 16.0, 3.0);
        color(&mut h.color, &d.highlight.color);
        color(&mut h.left_color, &d.highlight.left_color);
        color(&mut h.right_color, &d.highlight.right_color);
        color(&mut h.middle_color, &d.highlight.middle_color);

        let s = &mut self.spotlight;
        one_of(&mut s.shape, &["circle", "square"], "circle");
        clamp(&mut s.radius, 40.0, 900.0, 170.0);
        clamp(&mut s.dim, 0.1, 1.0, 0.7);
        color(&mut s.color, "#000000");

        let m = &mut self.magnifier;
        clamp(&mut m.zoom, 1.25, 8.0, 2.0);
        clamp(&mut m.width, 120.0, 1600.0, 460.0);
        clamp(&mut m.height, 80.0, 1200.0, 290.0);
        clamp(&mut m.border_width, 0.0, 12.0, 3.0);
        color(&mut m.border_color, &d.magnifier.border_color);

        let k = &mut self.keystrokes;
        one_of(&mut k.mode, &["all", "shortcuts"], "all");
        one_of(&mut k.position, &["bottom", "top", "bottom-left", "bottom-right"], "bottom");
        one_of(&mut k.style, &["dark", "light", "accent"], "dark");
        clamp(&mut k.size, 14.0, 80.0, 30.0);
        clamp(&mut k.duration_ms, 500.0, 10000.0, 1800.0);

        let e = &mut self.extras;
        color(&mut e.trail_color, &d.extras.trail_color);
        one_of(&mut e.trail_style, TRAIL_STYLES, "flame");
        clamp(&mut e.trail_size, 0.4, 3.0, 1.0);
        clamp(&mut e.trail_length, 150.0, 2500.0, 650.0);
        color(&mut e.crosshair_color, &d.extras.crosshair_color);
        one_of(&mut e.clock_position, &["top-left", "top-right", "bottom-left", "bottom-right"], "top-right");

        let p = &mut self.pen;
        one_of(&mut p.tool, TOOLS, "pen");
        color(&mut p.color, &d.pen.color);
        color(&mut p.laser_color, &d.pen.laser_color);
        clamp(&mut p.width, 1.0, 60.0, 4.0);
        clamp(&mut p.font_size, 10.0, 160.0, 34.0);
        clamp(&mut p.fade_seconds, 0.0, 60.0, 0.0);
        clamp(&mut p.smoothing, 0.0, 1.0, 0.5);
        clamp(&mut p.corner_radius, 2.0, 120.0, 16.0);
        one_of(&mut p.fill, &["none", "tint", "solid"], "none");
        one_of(&mut p.stamp, &["check", "cross", "star", "question", "exclaim", "heart"], "check");
        one_of(&mut p.marker_style, &["circle", "square", "pin", "outline", "badge"], "circle");
        one_of(&mut p.marker_format, &["123", "ABC", "abc", "roman"], "123");
        clamp(&mut p.marker_start, 1.0, 999.0, 1.0);
        p.marker_start = p.marker_start.round();
        p.palette.retain(|c| is_hex_color(c));
        p.palette.truncate(12);
        if p.palette.is_empty() {
            p.palette = d.pen.palette.clone();
        }

        let b = &mut self.board;
        one_of(&mut b.pattern, &["plain", "grid", "lines", "dots"], "plain");
        color(&mut b.white_color, &d.board.white_color);
        color(&mut b.black_color, &d.board.black_color);

        let t = &mut self.timer;
        clamp(&mut t.minutes, 0.1, 600.0, 5.0);
        clamp(&mut t.size, 20.0, 160.0, 44.0);
        one_of(&mut t.position, &["top-left", "top-right", "bottom-left", "bottom-right", "center"], "top-right");

        // Paths: keep them plain; no control characters.
        self.general.save_folder = self.general.save_folder.chars().filter(|c| !c.is_control()).collect();
        for s in [
            &mut self.shortcuts.draw,
            &mut self.shortcuts.highlight,
            &mut self.shortcuts.spotlight,
            &mut self.shortcuts.magnifier,
            &mut self.shortcuts.keystrokes,
            &mut self.shortcuts.laser,
            &mut self.shortcuts.whiteboard,
            &mut self.shortcuts.blackboard,
            &mut self.shortcuts.freeze,
            &mut self.shortcuts.clear,
            &mut self.shortcuts.hide,
            &mut self.shortcuts.toolbar,
            &mut self.shortcuts.screenshot,
            &mut self.shortcuts.timer,
        ] {
            *s = s.trim().chars().filter(|c| !c.is_control()).take(64).collect();
        }
    }
}

/// Recursive JSON merge patch (RFC 7396 without deletion).
pub fn merge(base: &mut Value, patch: &Value) {
    match (base, patch) {
        (Value::Object(b), Value::Object(p)) => {
            for (k, v) in p {
                match b.get_mut(k) {
                    Some(slot) if slot.is_object() && v.is_object() => merge(slot, v),
                    _ => {
                        b.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        (b, p) => *b = p.clone(),
    }
}

/// Apply a partial settings object. Type errors in the patch are rejected
/// as a whole so a bad value never half-applies.
pub fn apply_patch(current: &Settings, patch: &Value) -> Result<Settings, String> {
    let mut v = serde_json::to_value(current).map_err(|e| e.to_string())?;
    merge(&mut v, patch);
    let mut next: Settings = serde_json::from_value(v).map_err(|e| format!("Invalid setting: {e}"))?;
    next.sanitize();
    Ok(next)
}

pub fn load(path: &Path) -> Settings {
    let mut s = match std::fs::read_to_string(path) {
        Ok(text) => match serde_json::from_str::<Settings>(&text) {
            Ok(s) => s,
            Err(e) => {
                log::warn!("settings file is damaged ({e}); keeping a copy and using defaults");
                let _ = std::fs::copy(path, path.with_extension("damaged.json"));
                Settings::default()
            }
        },
        Err(_) => Settings::default(),
    };
    s.sanitize();
    s
}

pub fn save(path: &Path, s: &Settings) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp: PathBuf = path.with_extension("tmp");
    let text = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, text).map_err(|e| format!("Could not save settings: {e}"))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("Could not save settings: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn defaults_are_already_clean() {
        let mut s = Settings::default();
        let before = s.clone();
        s.sanitize();
        assert_eq!(s, before);
    }

    #[test]
    fn patch_merges_nested_values() {
        let s = Settings::default();
        let n = apply_patch(&s, &json!({"highlight": {"enabled": true, "size": 90}})).unwrap();
        assert!(n.highlight.enabled);
        assert_eq!(n.highlight.size, 90.0);
        assert_eq!(n.highlight.color, s.highlight.color);
        assert_eq!(n.pen, s.pen);
    }

    #[test]
    fn patch_clamps_and_rejects_bad_values() {
        let s = Settings::default();
        let n = apply_patch(&s, &json!({"highlight": {"size": 99999, "color": "red; drop"}, "pen": {"tool": "nuke"}}))
            .unwrap();
        assert_eq!(n.highlight.size, 300.0);
        assert_eq!(n.highlight.color, s.highlight.color);
        assert_eq!(n.pen.tool, "pen");
        assert!(apply_patch(&s, &json!({"highlight": {"size": "big"}})).is_err());
    }

    #[test]
    fn partial_file_loads_with_defaults() {
        let dir = std::env::temp_dir().join(format!("lp-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("settings.json");
        std::fs::write(&p, r##"{"pen":{"color":"#00ff00"}}"##).unwrap();
        let s = load(&p);
        assert_eq!(s.pen.color, "#00ff00");
        assert_eq!(s.pen.width, 4.0);
        std::fs::write(&p, "{not json").unwrap();
        assert_eq!(load(&p), Settings::default());
        save(&p, &s).unwrap();
        assert_eq!(load(&p), s);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn corner_size_is_kept_in_range() {
        let s = Settings::default();
        let n = apply_patch(&s, &json!({"pen": {"rounded": true, "cornerRadius": 500}})).unwrap();
        assert!(n.pen.rounded);
        assert_eq!(n.pen.corner_radius, 120.0);
        let n = apply_patch(&s, &json!({"pen": {"cornerRadius": 0}})).unwrap();
        assert_eq!(n.pen.corner_radius, 2.0);
    }

    #[test]
    fn new_effect_options_are_checked() {
        let s = Settings::default();
        let n = apply_patch(
            &s,
            &json!({"extras": {"trailStyle": "smoke", "trailSize": 9, "trailLength": 1},
                    "highlight": {"shape": "pulse"},
                    "pen": {"markerStyle": "pin", "markerFormat": "roman", "markerStart": 4.6}}),
        )
        .unwrap();
        assert_eq!(n.extras.trail_style, "smoke");
        assert_eq!(n.extras.trail_size, 3.0);
        assert_eq!(n.extras.trail_length, 150.0);
        assert_eq!(n.highlight.shape, "pulse");
        assert_eq!(n.pen.marker_style, "pin");
        assert_eq!(n.pen.marker_format, "roman");
        assert_eq!(n.pen.marker_start, 5.0);
        let bad = apply_patch(&s, &json!({"extras": {"trailStyle": "lava"}, "pen": {"markerStyle": "blob"}})).unwrap();
        assert_eq!(bad.extras.trail_style, "flame");
        assert_eq!(bad.pen.marker_style, "circle");
    }

    #[test]
    fn hex_colors() {
        assert!(is_hex_color("#fff"));
        assert!(is_hex_color("#a1b2c3"));
        assert!(is_hex_color("#a1b2c3dd"));
        assert!(!is_hex_color("fff"));
        assert!(!is_hex_color("#ggg"));
        assert!(!is_hex_color("#12345"));
    }
}
