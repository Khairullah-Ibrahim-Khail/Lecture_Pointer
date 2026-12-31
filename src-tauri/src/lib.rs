//! Lecture Pointer: pointer highlight, click rings, spotlight, magnifier,
//! keystroke display and on-screen drawing for teachers and presenters.
//!
//! Windows layout:
//! - `toolbar`   the floating control bar (never steals focus from the slide app)
//! - `overlay-N` one transparent, always-on-top window per monitor for the
//!   drawings, keystrokes, clock and timer; it lets the mouse through except
//!   while drawing, and is hidden when none of these is in use
//! - `settings`  created when opened
//!
//! The pointer effects (highlight, click rings, spotlight, crosshair, trail)
//! are small native windows instead (`effects`, `win::fx`): a full-screen web
//! window repainted on every mouse move was far too heavy during video calls.
//!
//! Rust owns the settings and the run-time state and broadcasts both to every
//! window; the windows render and send back small commands.

mod effects;
mod keys;
mod logger;
mod platform;
mod settings;
#[cfg(windows)]
mod win;

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use base64::Engine;
use serde::Serialize;
use serde_json::Value;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, RunEvent, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, Wry,
};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use settings::Settings;

// ---------------------------------------------------------------- state

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TimerState {
    pub active: bool,
    /// countdown | stopwatch
    pub mode: String,
    pub end_at: i64,
    pub started_at: i64,
    pub paused: bool,
    /// While paused: milliseconds left (countdown) or elapsed (stopwatch).
    pub paused_value: i64,
    pub total_ms: i64,
}

impl Default for TimerState {
    fn default() -> Self {
        TimerState {
            active: false,
            mode: "countdown".into(),
            end_at: 0,
            started_at: 0,
            paused: false,
            paused_value: 0,
            total_ms: 0,
        }
    }
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Runtime {
    pub drawing: bool,
    /// none | white | black
    pub board: String,
    pub hidden: bool,
    pub frozen: bool,
    pub page: u32,
    pub pages: u32,
    pub toolbar: bool,
    pub timer: TimerState,
}

impl Default for Runtime {
    fn default() -> Self {
        Runtime {
            drawing: false,
            board: "none".into(),
            hidden: false,
            frozen: false,
            page: 0,
            pages: 1,
            toolbar: false,
            timer: TimerState::default(),
        }
    }
}

struct TrayChecks {
    draw: CheckMenuItem<Wry>,
    highlight: CheckMenuItem<Wry>,
    spotlight: CheckMenuItem<Wry>,
    magnifier: CheckMenuItem<Wry>,
    keystrokes: CheckMenuItem<Wry>,
}

pub struct AppState {
    settings: Mutex<Settings>,
    /// Held for a whole read-change-save of the settings, so two quick changes
    /// (a toolbar click and a shortcut, say) can never overwrite each other.
    settings_writer: Mutex<()>,
    settings_path: PathBuf,
    log_path: PathBuf,
    rt: Mutex<Runtime>,
    undo: Mutex<Vec<String>>,
    redo: Mutex<Vec<String>>,
    content: Mutex<HashSet<String>>,
    click_through: Mutex<std::collections::HashMap<String, bool>>,
    prev_fg: AtomicIsize,
    shortcuts: Mutex<Vec<(u32, String)>>,
    shortcut_errors: Mutex<Vec<String>>,
    tray: Mutex<Option<TrayChecks>>,
    shortcuts_only: AtomicBool,
    reset_keys: AtomicBool,
    busy: AtomicBool,
    /// Bumped on every toolbar move; the position is saved once moves stop.
    toolbar_moves: AtomicU64,
    /// When we last moved the toolbar ourselves (those moves are not saved).
    toolbar_placed: Mutex<Option<Instant>>,
}

fn state(app: &AppHandle) -> tauri::State<'_, AppState> {
    app.state::<AppState>()
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

#[cfg(windows)]
fn hwnd_of(w: &WebviewWindow) -> isize {
    w.hwnd().map(|h| h.0 as isize).unwrap_or(0)
}
#[cfg(not(windows))]
fn hwnd_of(_w: &WebviewWindow) -> isize {
    0
}

/// Tell WebView2 that a page is hidden and may stay small (its memory is given
/// back to Windows), or that it is about to be seen again. Hiding the window
/// alone does not tell it: the page would keep running as if on screen.
#[cfg(windows)]
fn memory_low(w: &WebviewWindow, low: bool) {
    let _ = w.with_webview(move |pw| unsafe {
        use webview2_com::Microsoft::Web::WebView2::Win32::{
            ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
        };
        use windows_core::Interface;
        let controller = pw.controller();
        if !low {
            let _ = controller.SetIsVisible(true);
        }
        let Ok(core) = controller.CoreWebView2() else { return };
        let Ok(core) = core.cast::<ICoreWebView2_19>() else { return };
        let level = if low { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL };
        let _ = core.SetMemoryUsageTargetLevel(level);
        if low {
            let _ = controller.SetIsVisible(false);
        }
    });
}
#[cfg(not(windows))]
fn memory_low(_w: &WebviewWindow, _low: bool) {}

/// Put a hidden window's page in low-memory mode once it has loaded and settled
/// (trimmed earlier, it grows back while it starts up), unless it was shown
/// in the meantime.
fn memory_low_later(w: &WebviewWindow, hidden: fn(&WebviewWindow) -> bool) {
    let w = w.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(20));
        if hidden(&w) {
            memory_low(&w, true);
        }
    });
}

fn overlays(app: &AppHandle) -> Vec<WebviewWindow> {
    let mut v: Vec<(String, WebviewWindow)> =
        app.webview_windows().into_iter().filter(|(l, _)| l.starts_with("overlay-")).collect();
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v.into_iter().map(|(_, w)| w).collect()
}

fn is_ours(app: &AppHandle, h: isize) -> bool {
    h != 0 && app.webview_windows().values().any(|w| hwnd_of(w) == h)
}

fn window_rect(w: &WebviewWindow) -> Option<(i32, i32, i32, i32)> {
    let p = w.outer_position().ok()?;
    let s = w.outer_size().ok()?;
    Some((p.x, p.y, s.width as i32, s.height as i32))
}

fn overlay_at_cursor(app: &AppHandle) -> Option<WebviewWindow> {
    let (x, y) = platform::cursor_pos();
    let list = overlays(app);
    list.iter()
        .find(|w| window_rect(w).map(|(l, t, wd, ht)| x >= l && x < l + wd && y >= t && y < t + ht).unwrap_or(false))
        .cloned()
        .or_else(|| list.into_iter().next())
}

// ---------------------------------------------------------------- events

#[derive(Serialize, Clone)]
struct Cmd {
    target: Option<String>,
    cmd: String,
}

#[derive(Serialize, Clone)]
struct Toast {
    kind: String,
    text: String,
    path: Option<String>,
}

fn emit_runtime(app: &AppHandle) {
    let rt = lock(&state(app).rt).clone();
    let _ = app.emit("lp://runtime", rt);
}

fn emit_settings(app: &AppHandle) {
    let s = lock(&state(app).settings).clone();
    let _ = app.emit("lp://settings", s);
}

fn send_cmd(app: &AppHandle, target: Option<String>, cmd: &str) {
    let _ = app.emit("lp://cmd", Cmd { target, cmd: cmd.into() });
}

fn toast(app: &AppHandle, kind: &str, text: impl Into<String>, path: Option<String>) {
    let _ = app.emit("lp://toast", Toast { kind: kind.into(), text: text.into(), path });
}

// ---------------------------------------------------------------- windows

/// One overlay per monitor, each covering its whole monitor.
fn ensure_overlays(app: &AppHandle) {
    let monitors = match app.available_monitors() {
        Ok(m) if !m.is_empty() => m,
        _ => return,
    };
    for (i, m) in monitors.iter().enumerate() {
        let label = format!("overlay-{i}");
        let pos = *m.position();
        let size = *m.size();
        let w = match app.get_webview_window(&label) {
            Some(w) => w,
            None => {
                let built = WebviewWindowBuilder::new(app, &label, WebviewUrl::App("overlay.html".into()))
                    .additional_browser_args(BROWSER_ARGS)
                    .title("Lecture Pointer overlay")
                    .transparent(true)
                    .decorations(false)
                    .always_on_top(true)
                    .skip_taskbar(true)
                    .resizable(false)
                    .shadow(false)
                    .focused(false)
                    .focusable(false)
                    .visible(false)
                    .build();
                match built {
                    Ok(w) => {
                        let _ = w.set_ignore_cursor_events(true);
                        lock(&state(app).click_through).insert(label.clone(), true);
                        memory_low_later(&w, |w| !w.is_visible().unwrap_or(true));
                        // Activating an overlay (it is clicked when drawing starts) moves it to
                        // the top of the always-on-top windows, over the toolbar: lift the
                        // toolbar back so its buttons stay clickable.
                        let h = app.clone();
                        w.on_window_event(move |e| {
                            if matches!(e, tauri::WindowEvent::Focused(true)) {
                                raise_toolbar(&h);
                            }
                        });
                        w
                    }
                    Err(e) => {
                        log::error!("could not create {label}: {e}");
                        continue;
                    }
                }
            }
        };
        let same = w.outer_position().ok() == Some(pos) && w.outer_size().ok() == Some(size);
        if !same {
            let _ = w.set_position(PhysicalPosition::new(pos.x, pos.y));
            let _ = w.set_size(PhysicalSize::new(size.width, size.height));
            let _ = w.set_position(PhysicalPosition::new(pos.x, pos.y));
        }
    }
    for w in overlays(app) {
        let idx = w.label().strip_prefix("overlay-").and_then(|n| n.parse::<usize>().ok());
        if idx.map(|i| i >= monitors.len()).unwrap_or(false) {
            lock(&state(app).content).remove(w.label());
            lock(&state(app).click_through).remove(w.label());
            let _ = w.destroy();
        }
    }
}

/// Does the web overlay have something to show besides drawings?
/// (Pointer effects are separate native windows.)
fn overlay_extras_on(s: &Settings, rt: &Runtime) -> bool {
    s.keystrokes.enabled || s.extras.clock || rt.timer.active
}

/// Show without taking focus. Our windows are created non-focusable, so the
/// window library's own `show` never activates them; using it (instead of raw
/// Win32 calls) keeps its idea of "visible" correct, which matters because it
/// re-applies visibility on every style change.
fn show_quietly(w: &WebviewWindow) {
    let _ = w.show();
}

/// Make windows, hooks and the lens match the current settings and state.
fn sync(app: &AppHandle) {
    let st = state(app);
    let s = lock(&st.settings).clone();
    let rt = lock(&st.rt).clone();
    let content = lock(&st.content).clone();
    let effects = overlay_extras_on(&s, &rt);
    for w in overlays(app) {
        let has = content.contains(w.label()) && !rt.hidden;
        let need = rt.drawing || rt.board != "none" || rt.frozen || effects || has;
        let through = !rt.drawing;
        let changed = lock(&st.click_through).insert(w.label().to_string(), through) != Some(through);
        if changed {
            // Focusable only while drawing (for Esc and tool keys).
            let _ = w.set_focusable(!through);
            let _ = w.set_ignore_cursor_events(through);
        }
        let visible = w.is_visible().unwrap_or(false);
        if need {
            if !visible {
                memory_low(&w, false);
                show_quietly(&w);
            }
            platform::raise_topmost(hwnd_of(&w));
        } else if visible {
            let _ = w.hide();
            memory_low(&w, true);
        }
    }
    let mouse = s.highlight.enabled || s.spotlight.enabled || s.extras.trail || s.extras.crosshair || s.keystrokes.enabled;
    if s.keystrokes.enabled {
        st.reset_keys.store(true, Ordering::Relaxed);
    }
    platform::input_wanted(mouse, s.keystrokes.enabled);
    platform::fx_apply(&s);
    // Tell the overlays which screen the pointer is on (for keystrokes and the drawing hint).
    emit_cursor(app);
    st.shortcuts_only.store(s.keystrokes.mode == "shortcuts", Ordering::Relaxed);
    platform::lens(&s.magnifier, s.magnifier.enabled && !st.busy.load(Ordering::Relaxed));
    raise_toolbar(app);
    let tray = lock(&st.tray);
    if let Some(t) = tray.as_ref() {
        let _ = t.draw.set_checked(rt.drawing);
        let _ = t.highlight.set_checked(s.highlight.enabled);
        let _ = t.spotlight.set_checked(s.spotlight.enabled);
        let _ = t.magnifier.set_checked(s.magnifier.enabled);
        let _ = t.keystrokes.set_checked(s.keystrokes.enabled);
    }
}

/// Send the pointer position to the overlay windows only. Sent on changes
/// and with each keystroke, never on every mouse move.
fn emit_cursor(app: &AppHandle) {
    let p = platform::cursor_pos();
    let _ = app.emit_filter("lp://cursor", [p.0, p.1], |t| match t {
        tauri::EventTarget::WebviewWindow { label } | tauri::EventTarget::Webview { label } | tauri::EventTarget::Window { label } => {
            label.starts_with("overlay-")
        }
        _ => false,
    });
}

/// The toolbar is on screen (not hidden, not minimized to the taskbar).
fn toolbar_shown(tb: &WebviewWindow) -> bool {
    tb.is_visible().unwrap_or(false) && !platform::is_minimized(hwnd_of(tb))
}

/// Put the pointer effects above the overlays, and the toolbar above both (if it is showing).
fn raise_toolbar(app: &AppHandle) {
    platform::fx_raise();
    if let Some(tb) = app.get_webview_window("toolbar") {
        if toolbar_shown(&tb) {
            platform::raise_topmost(hwnd_of(&tb));
        }
    }
}

/// Show the toolbar, or put it away as a button on the taskbar
/// (click that button, the tray icon or the shortcut to bring it back).
fn set_toolbar(app: &AppHandle, show: bool) {
    let Some(tb) = app.get_webview_window("toolbar") else { return };
    let h = hwnd_of(&tb);
    if show {
        memory_low(&tb, false);
        if platform::is_minimized(h) {
            platform::restore_quietly(h);
        }
        show_quietly(&tb);
        let _ = tb.set_skip_taskbar(true);
        platform::raise_topmost(h);
    } else {
        let _ = tb.set_skip_taskbar(false);
        platform::minimize_quietly(h);
        memory_low(&tb, true);
    }
    lock(&state(app).rt).toolbar = show;
    emit_runtime(app);
}

/// The toolbar came back from the taskbar (the teacher clicked its button there).
fn toolbar_restored(app: &AppHandle) {
    let Some(tb) = app.get_webview_window("toolbar") else { return };
    if lock(&state(app).rt).toolbar || !toolbar_shown(&tb) {
        return;
    }
    memory_low(&tb, false);
    let _ = tb.set_skip_taskbar(true);
    platform::raise_topmost(hwnd_of(&tb));
    lock(&state(app).rt).toolbar = true;
    emit_runtime(app);
}

/// Remember where the toolbar was left, once it stops moving.
fn toolbar_moved(app: &AppHandle, pos: PhysicalPosition<i32>) {
    let Some(tb) = app.get_webview_window("toolbar") else { return };
    if !toolbar_shown(&tb) {
        return; // minimized windows sit far off screen
    }
    if lock(&state(app).toolbar_placed).is_some_and(|t| t.elapsed() < Duration::from_millis(400)) {
        return; // our own adjustment, not the teacher's choice
    }
    let gen = state(app).toolbar_moves.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(700));
        if state(&app).toolbar_moves.load(Ordering::SeqCst) == gen {
            change_settings(&app, |s| s.general.toolbar_pos = Some([pos.x, pos.y]));
        }
    });
}

/// Keep the whole toolbar on screen: it opens where the teacher left it, and when it
/// grows (a panel opens) near a screen edge it shifts just enough to stay visible,
/// then goes back when it shrinks again.
fn place_toolbar(app: &AppHandle) {
    let Some(tb) = app.get_webview_window("toolbar") else { return };
    if !toolbar_shown(&tb) {
        return;
    }
    let saved = lock(&state(app).settings).general.toolbar_pos.filter(|p| on_some_screen(&tb, *p));
    let Some(anchor) = saved.map(|p| PhysicalPosition::new(p[0], p[1])).or_else(|| toolbar_home(&tb)) else { return };
    let Ok(size) = tb.outer_size() else { return };
    let mon = tb.monitor_from_point(anchor.x as f64 + 12.0, anchor.y as f64 + 12.0).ok().flatten().or_else(|| tb.current_monitor().ok().flatten());
    let Some(mon) = mon else { return };
    let wa = mon.work_area();
    let (w, h) = (size.width as i32, size.height as i32);
    let x = anchor.x.min(wa.position.x + wa.size.width as i32 - w).max(wa.position.x);
    let y = anchor.y.min(wa.position.y + wa.size.height as i32 - h).max(wa.position.y);
    if tb.outer_position().ok() != Some(PhysicalPosition::new(x, y)) {
        *lock(&state(app).toolbar_placed) = Some(Instant::now());
        let _ = tb.set_position(PhysicalPosition::new(x, y));
    }
}

/// Bottom centre of the main screen.
fn toolbar_home(tb: &WebviewWindow) -> Option<PhysicalPosition<i32>> {
    let m = tb.primary_monitor().ok()??;
    let scale = m.scale_factor();
    let size = tb.outer_size().unwrap_or(PhysicalSize::new(900, 128));
    let x = m.position().x + (m.size().width as i32 - size.width as i32) / 2;
    let y = m.position().y + m.size().height as i32 - size.height as i32 - (64.0 * scale) as i32;
    Some(PhysicalPosition::new(x, y))
}

/// A saved spot is used only while some screen still shows the toolbar's grip.
fn on_some_screen(tb: &WebviewWindow, p: [i32; 2]) -> bool {
    let (x, y) = (p[0] + 12, p[1] + 12);
    tb.available_monitors().unwrap_or_default().iter().any(|m| {
        let (mx, my) = (m.position().x, m.position().y);
        x >= mx && y >= my && x < mx + m.size().width as i32 - 8 && y < my + m.size().height as i32 - 8
    })
}

fn open_settings(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("settings") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let built = WebviewWindowBuilder::new(app, "settings", WebviewUrl::App("settings.html".into()))
        .additional_browser_args(BROWSER_ARGS)
        .title("Lecture Pointer - Settings")
        .inner_size(1120.0, 780.0)
        .min_inner_size(860.0, 580.0)
        .center()
        .build();
    if let Err(e) = built {
        log::error!("could not open settings: {e}");
    }
}

// ---------------------------------------------------------------- settings

fn store_settings(app: &AppHandle, next: Settings) -> Result<Settings, String> {
    let st = state(app);
    let prev = lock(&st.settings).clone();
    if next == prev {
        return Ok(prev);
    }
    settings::save(&st.settings_path, &next)?;
    *lock(&st.settings) = next.clone();
    if prev.shortcuts != next.shortcuts {
        register_shortcuts(app);
    }
    if prev.general.autostart != next.general.autostart {
        let al = app.autolaunch();
        let r = if next.general.autostart { al.enable() } else { al.disable() };
        if let Err(e) = r {
            log::warn!("autostart change failed: {e}");
            toast(app, "error", format!("Could not change 'Start with Windows': {e}"), None);
        }
    }
    emit_settings(app);
    sync(app);
    Ok(next)
}

/// Read the current settings, build the next ones from them and store them,
/// one change at a time.
fn update_settings(app: &AppHandle, f: impl FnOnce(&Settings) -> Result<Settings, String>) -> Result<Settings, String> {
    let st = state(app);
    let _turn = lock(&st.settings_writer);
    let current = lock(&st.settings).clone();
    let next = f(&current)?;
    store_settings(app, next)
}

fn change_settings(app: &AppHandle, f: impl FnOnce(&mut Settings)) {
    let r = update_settings(app, |cur| {
        let mut s = cur.clone();
        f(&mut s);
        s.sanitize();
        Ok(s)
    });
    if let Err(e) = r {
        toast(app, "error", e, None);
    }
}

// ---------------------------------------------------------------- shortcuts

/// "Ctrl+Shift+1" style text into the form the shortcut parser expects.
pub fn normalize_accelerator(s: &str) -> String {
    s.split('+')
        .map(|p| match p.trim().to_ascii_lowercase().as_str() {
            "ctrl" | "control" => "Control".to_string(),
            "win" | "super" | "meta" | "cmd" => "Super".to_string(),
            "alt" | "option" => "Alt".to_string(),
            "shift" => "Shift".to_string(),
            _ => p.trim().to_string(),
        })
        .collect::<Vec<_>>()
        .join("+")
}

fn register_shortcuts(app: &AppHandle) {
    let st = state(app);
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    let pairs = lock(&st.settings).shortcuts.pairs();
    let mut map = Vec::new();
    let mut errors = Vec::new();
    for (action, accel) in pairs {
        if accel.is_empty() {
            continue;
        }
        match normalize_accelerator(&accel).parse::<Shortcut>() {
            Ok(sc) => {
                if map.iter().any(|(id, _)| *id == sc.id()) {
                    errors.push(format!("{accel} is used twice"));
                    continue;
                }
                match gs.register(sc) {
                    Ok(()) => map.push((sc.id(), action.to_string())),
                    Err(e) => errors.push(format!("{accel}: already used by another program ({e})")),
                }
            }
            Err(e) => errors.push(format!("{accel}: not a valid shortcut ({e})")),
        }
    }
    for e in &errors {
        log::warn!("shortcut: {e}");
    }
    *lock(&st.shortcuts) = map;
    *lock(&st.shortcut_errors) = errors.clone();
    let _ = app.emit("lp://shortcut-errors", errors);
}

// ---------------------------------------------------------------- actions

fn set_drawing(app: &AppHandle, on: bool) {
    let st = state(app);
    {
        let mut rt = lock(&st.rt);
        if rt.drawing == on {
            return;
        }
        rt.drawing = on;
    }
    if on {
        let fg = platform::foreground();
        if !is_ours(app, fg) {
            st.prev_fg.store(fg, Ordering::SeqCst);
        }
        ensure_overlays(app);
        sync(app);
        if let Some(w) = overlay_at_cursor(app) {
            platform::force_foreground(hwnd_of(&w));
            let _ = w.set_focus();
        }
        if !lock(&st.rt).toolbar {
            set_toolbar(app, true);
        } else {
            raise_toolbar(app);
        }
    } else {
        let (clear, was_frozen) = {
            let s = lock(&st.settings);
            let rt = lock(&st.rt);
            (s.general.clear_on_exit_draw, rt.frozen)
        };
        if clear {
            send_cmd(app, None, "clear");
        }
        if was_frozen {
            lock(&st.rt).frozen = false;
            let _ = app.emit("lp://freeze", FreezeImage { target: None, url: None });
        }
        sync(app);
        platform::restore_foreground(st.prev_fg.load(Ordering::SeqCst));
    }
    emit_runtime(app);
}

fn set_board(app: &AppHandle, kind: &str) {
    let st = state(app);
    let turn_on = {
        let mut rt = lock(&st.rt);
        if rt.board == kind || kind == "none" {
            rt.board = "none".into();
            false
        } else {
            rt.board = kind.into();
            true
        }
    };
    if turn_on {
        ensure_overlays(app);
        set_drawing(app, true);
    }
    sync(app);
    emit_runtime(app);
}

fn history(app: &AppHandle, redo: bool) {
    let st = state(app);
    let (from, to) = if redo { (&st.redo, &st.undo) } else { (&st.undo, &st.redo) };
    let label = lock(from).pop();
    if let Some(label) = label {
        lock(to).push(label.clone());
        send_cmd(app, Some(label), if redo { "redo" } else { "undo" });
    }
}

#[derive(Serialize, Clone)]
struct FreezeImage {
    target: Option<String>,
    url: Option<String>,
}

#[derive(Serialize, Clone)]
struct Snap {
    /// none | effects | all
    hide: String,
}

/// Hide our own visuals for a moment so a capture shows only what should be in it.
fn with_snap<T>(app: &AppHandle, hide: &str, f: impl FnOnce() -> T) -> T {
    let st = state(app);
    let toolbar_visible = app.get_webview_window("toolbar").map(|t| toolbar_shown(&t)).unwrap_or(false);
    if toolbar_visible {
        if let Some(t) = app.get_webview_window("toolbar") {
            let _ = t.hide();
        }
    }
    let s = lock(&st.settings).clone();
    if s.magnifier.enabled {
        platform::lens(&s.magnifier, false);
    }
    let _ = app.emit("lp://snap", Snap { hide: hide.into() });
    platform::fx_hide(hide != "none");
    std::thread::sleep(Duration::from_millis(220));
    let out = f();
    let _ = app.emit("lp://snap", Snap { hide: "none".into() });
    platform::fx_hide(false);
    if toolbar_visible {
        if let Some(t) = app.get_webview_window("toolbar") {
            show_quietly(&t);
            platform::raise_topmost(hwnd_of(&t));
        }
    }
    if s.magnifier.enabled {
        platform::lens(&s.magnifier, true);
    }
    out
}

fn freeze(app: &AppHandle, on: bool) {
    let st = state(app);
    if !on {
        lock(&st.rt).frozen = false;
        let _ = app.emit("lp://freeze", FreezeImage { target: None, url: None });
        sync(app);
        emit_runtime(app);
        return;
    }
    if st.busy.swap(true, Ordering::SeqCst) {
        return;
    }
    ensure_overlays(app);
    let list = overlays(app);
    let shots = with_snap(app, "all", || {
        list.iter()
            .filter_map(|w| {
                let (x, y, wd, ht) = window_rect(w)?;
                let img = platform::capture(x, y, wd, ht).map_err(|e| log::error!("freeze: {e}")).ok()?;
                let png = platform::encode_png(&img).ok()?;
                Some((w.label().to_string(), png))
            })
            .collect::<Vec<_>>()
    });
    st.busy.store(false, Ordering::SeqCst);
    if shots.is_empty() {
        toast(app, "error", "Could not freeze the screen.", None);
        return;
    }
    for (label, png) in shots {
        let url = format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png));
        let _ = app.emit("lp://freeze", FreezeImage { target: Some(label), url: Some(url) });
    }
    lock(&st.rt).frozen = true;
    set_drawing(app, true);
    sync(app);
    emit_runtime(app);
}

/// Save (or copy) the monitor under the mouse, with drawings, without the
/// toolbar, pointer effects or magnifier.
fn screenshot(app: &AppHandle, copy_only: bool) -> Result<String, String> {
    let st = state(app);
    if st.busy.swap(true, Ordering::SeqCst) {
        return Err("Busy, try again.".into());
    }
    let rect = overlay_at_cursor(app).and_then(|w| window_rect(&w)).or_else(|| {
        let m = app.primary_monitor().ok()??;
        Some((m.position().x, m.position().y, m.size().width as i32, m.size().height as i32))
    });
    let result = match rect {
        Some((x, y, w, h)) => with_snap(app, "effects", || platform::capture(x, y, w, h)),
        None => Err("No monitor found.".into()),
    };
    st.busy.store(false, Ordering::SeqCst);
    let img = result?;
    let s = lock(&st.settings).clone();
    if copy_only {
        platform::copy_image(&img)?;
        return Ok("Copied the screen to the clipboard.".into());
    }
    let path = platform::save_png(&img, &s.general.save_folder)?;
    if s.general.copy_after_save {
        let _ = platform::copy_image(&img);
    }
    Ok(path.to_string_lossy().to_string())
}

fn timer_start_inner(app: &AppHandle, mode: &str, minutes: f64) {
    let now = now_ms();
    let total = (minutes.clamp(0.05, 600.0) * 60_000.0) as i64;
    lock(&state(app).rt).timer = TimerState {
        active: true,
        mode: if mode == "stopwatch" { "stopwatch".into() } else { "countdown".into() },
        end_at: now + total,
        started_at: now,
        paused: false,
        paused_value: 0,
        total_ms: total,
    };
    ensure_overlays(app);
    sync(app);
    emit_runtime(app);
}

fn quit(app: &AppHandle) {
    platform::shutdown();
    let prev = state(app).prev_fg.load(Ordering::SeqCst);
    if lock(&state(app).rt).drawing {
        platform::restore_foreground(prev);
    }
    app.exit(0);
}

fn action(app: &AppHandle, name: &str) {
    let st = state(app);
    match name {
        "draw" => {
            let on = !lock(&st.rt).drawing;
            set_drawing(app, on);
        }
        "drawOn" => set_drawing(app, true),
        "mouse" => set_drawing(app, false),
        "highlight" => change_settings(app, |s| s.highlight.enabled = !s.highlight.enabled),
        "spotlight" => change_settings(app, |s| s.spotlight.enabled = !s.spotlight.enabled),
        "magnifier" => change_settings(app, |s| s.magnifier.enabled = !s.magnifier.enabled),
        "keystrokes" => change_settings(app, |s| s.keystrokes.enabled = !s.keystrokes.enabled),
        "trail" => change_settings(app, |s| s.extras.trail = !s.extras.trail),
        "crosshair" => change_settings(app, |s| s.extras.crosshair = !s.extras.crosshair),
        "clock" => {
            ensure_overlays(app);
            change_settings(app, |s| s.extras.clock = !s.extras.clock)
        }
        "laser" => {
            let drawing = lock(&st.rt).drawing;
            let tool = lock(&st.settings).pen.tool.clone();
            if drawing && tool == "laser" {
                set_drawing(app, false);
            } else {
                change_settings(app, |s| s.pen.tool = "laser".into());
                set_drawing(app, true);
            }
        }
        "whiteboard" => set_board(app, "white"),
        "blackboard" => set_board(app, "black"),
        "boardOff" => set_board(app, "none"),
        "pageNext" => {
            {
                let mut rt = lock(&st.rt);
                rt.page += 1;
                if rt.page >= rt.pages {
                    rt.pages = rt.page + 1;
                }
            }
            emit_runtime(app);
        }
        "pagePrev" => {
            {
                let mut rt = lock(&st.rt);
                rt.page = rt.page.saturating_sub(1);
            }
            emit_runtime(app);
        }
        "freeze" => {
            let on = !lock(&st.rt).frozen;
            freeze(app, on);
        }
        "clear" => send_cmd(app, None, "clear"),
        "undo" => history(app, false),
        "redo" => history(app, true),
        "hide" => {
            {
                let mut rt = lock(&st.rt);
                rt.hidden = !rt.hidden;
            }
            sync(app);
            emit_runtime(app);
        }
        "toolbar" => {
            let show = !app.get_webview_window("toolbar").map(|t| toolbar_shown(&t)).unwrap_or(false);
            set_toolbar(app, show);
        }
        "showToolbar" => set_toolbar(app, true),
        "hideToolbar" => set_toolbar(app, false),
        "toolbarHome" => {
            change_settings(app, |s| s.general.toolbar_pos = None);
            place_toolbar(app);
        }
        "settings" => open_settings(app),
        "screenshot" | "copy" => match screenshot(app, name == "copy") {
            Ok(msg) if name == "copy" => toast(app, "ok", msg, None),
            Ok(path) => toast(app, "ok", "Saved the screen as a picture.", Some(path)),
            Err(e) => toast(app, "error", e, None),
        },
        "timer" => {
            let active = lock(&st.rt).timer.active;
            if active {
                lock(&st.rt).timer.active = false;
                sync(app);
                emit_runtime(app);
            } else {
                let m = lock(&st.settings).timer.minutes;
                timer_start_inner(app, "countdown", m);
            }
        }
        "quit" => quit(app),
        other => match tool_action(other) {
            // `tool:rect` etc.: pick that tool and start drawing.
            Some(tool) => {
                let tool = tool.to_string();
                change_settings(app, move |s| s.pen.tool = tool);
                set_drawing(app, true);
            }
            None => log::warn!("unknown action {other}"),
        },
    }
}

/// Actions that may be started from the command line
/// (`lecture-pointer.exe --action highlight`), e.g. by a clicker or Stream Deck.
pub const CLI_ACTIONS: &[&str] = &[
    "draw", "drawOn", "mouse", "highlight", "spotlight", "magnifier", "keystrokes", "trail", "crosshair", "clock",
    "laser", "whiteboard", "blackboard", "boardOff", "pageNext", "pagePrev", "freeze", "clear", "undo", "redo",
    "hide", "toolbar", "showToolbar", "hideToolbar", "toolbarHome", "settings", "screenshot", "copy", "timer", "quit",
];

/// `tool:<name>` with a known drawing tool gives that tool.
fn tool_action(name: &str) -> Option<&'static str> {
    let t = name.strip_prefix("tool:")?;
    settings::TOOLS.iter().copied().find(|k| *k == t)
}

/// Every `--action <name>` in the arguments, in order; unknown names are dropped.
pub fn cli_actions(args: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let name = if a == "--action" {
            it.next().cloned()
        } else {
            a.strip_prefix("--action=").map(str::to_string)
        };
        if let Some(n) = name {
            if CLI_ACTIONS.contains(&n.as_str()) || tool_action(&n).is_some() {
                out.push(n);
            } else {
                log::warn!("ignored unknown --action {n}");
            }
        }
    }
    out
}

fn spawn_action(app: &AppHandle, name: &str) {
    let app = app.clone();
    let name = name.to_string();
    tauri::async_runtime::spawn_blocking(move || action(&app, &name));
}

// ---------------------------------------------------------------- input pump

/// Forward mouse and key events from the hooks: pointer moves and clicks
/// wake the effect windows, keystrokes go to the overlays.
fn start_input_pump(app: AppHandle) {
    let (tx, rx) = std::sync::mpsc::channel::<platform::InputMsg>();
    platform::start_input(tx);
    std::thread::Builder::new()
        .name("input-pump".into())
        .spawn(move || {
            let mut fmt = keys::KeyFormatter::new();
            for msg in rx {
                match msg {
                    platform::InputMsg::Move => {
                        platform::move_handled();
                        platform::fx_wake();
                    }
                    platform::InputMsg::Button { button, down } => {
                        if down {
                            let (x, y) = platform::cursor_pos();
                            platform::fx_click(x, y, button);
                        }
                    }
                    platform::InputMsg::Key { vk, scan, down } => {
                        let st = state(&app);
                        if st.reset_keys.swap(false, Ordering::Relaxed) {
                            fmt.reset();
                        }
                        let only = st.shortcuts_only.load(Ordering::Relaxed);
                        let shift = fmt.shift_down();
                        if let Some(out) = fmt.feed(vk, down, only, || platform::key_char(vk, scan, shift)) {
                            // Show it on the screen the pointer is on.
                            emit_cursor(&app);
                            let _ = app.emit("lp://key", out);
                        }
                    }
                }
            }
        })
        .expect("spawn input pump");
}

// ---------------------------------------------------------------- commands

#[tauri::command]
fn get_settings(app: AppHandle) -> Settings {
    lock(&state(&app).settings).clone()
}

#[tauri::command]
fn get_defaults() -> Settings {
    Settings::default()
}

#[tauri::command]
async fn patch_settings(app: AppHandle, patch: Value) -> Result<Settings, String> {
    tauri::async_runtime::spawn_blocking(move || update_settings(&app, |cur| settings::apply_patch(cur, &patch)))
        .await
        .map_err(|e| e.to_string())?
}

/// Reset one section (e.g. "highlight") or everything when `section` is empty.
#[tauri::command]
async fn reset_settings(app: AppHandle, section: String) -> Result<Settings, String> {
    let reset = move |current: &Settings| -> Result<Settings, String> {
        if section.is_empty() {
            return Ok(Settings::default());
        }
        let d = serde_json::to_value(Settings::default()).map_err(|e| e.to_string())?;
        let part = d.get(&section).cloned().ok_or_else(|| format!("Unknown section {section}"))?;
        let mut v = serde_json::to_value(current).map_err(|e| e.to_string())?;
        v[&section] = part;
        let mut s: Settings = serde_json::from_value(v).map_err(|e| e.to_string())?;
        s.sanitize();
        Ok(s)
    };
    tauri::async_runtime::spawn_blocking(move || update_settings(&app, reset)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn get_runtime(app: AppHandle) -> Runtime {
    lock(&state(&app).rt).clone()
}

/// Mouse position in physical screen pixels.
#[tauri::command]
fn cursor_pos() -> [i32; 2] {
    let (x, y) = platform::cursor_pos();
    [x, y]
}

#[tauri::command]
fn run_action(app: AppHandle, name: String) {
    spawn_action(&app, &name);
}

#[tauri::command]
fn history_push(window: WebviewWindow, app: AppHandle) {
    raise_toolbar(&app);
    let st = state(&app);
    lock(&st.undo).push(window.label().to_string());
    lock(&st.redo).clear();
    let mut u = lock(&st.undo);
    let excess = u.len().saturating_sub(500);
    if excess > 0 {
        u.drain(..excess);
    }
}

#[tauri::command]
fn content_changed(window: WebviewWindow, app: AppHandle, has: bool) {
    {
        let st = state(&app);
        let mut c = lock(&st.content);
        if has {
            c.insert(window.label().to_string());
        } else {
            c.remove(window.label());
        }
    }
    let app2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || sync(&app2));
}

#[tauri::command]
fn timer_start(app: AppHandle, mode: String, minutes: f64) {
    timer_start_inner(&app, &mode, minutes);
}

#[tauri::command]
fn timer_pause(app: AppHandle) {
    let now = now_ms();
    {
        let st = state(&app);
        let mut rt = lock(&st.rt);
        let t = &mut rt.timer;
        if !t.active {
            return;
        }
        if t.paused {
            if t.mode == "countdown" {
                t.end_at = now + t.paused_value;
            } else {
                t.started_at = now - t.paused_value;
            }
            t.paused = false;
        } else {
            t.paused_value = if t.mode == "countdown" { (t.end_at - now).max(0) } else { now - t.started_at };
            t.paused = true;
        }
    }
    emit_runtime(&app);
}

#[tauri::command]
fn timer_stop(app: AppHandle) {
    lock(&state(&app).rt).timer.active = false;
    sync(&app);
    emit_runtime(&app);
}

/// Open a folder, or a picture / log / settings file, in its usual app.
/// Anything else (programs, scripts, links) is refused.
#[tauri::command]
fn open_path(path: String) -> Result<(), String> {
    let p = std::path::Path::new(path.trim());
    if path.trim().is_empty() {
        return Err("Nothing to open".into());
    }
    if !p.exists() && p == platform::default_save_dir().as_path() {
        std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    if !p.exists() {
        return Err(format!("{} does not exist", p.display()));
    }
    let allowed = p.is_dir()
        || matches!(
            p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(),
            Some("png" | "log" | "json" | "txt")
        );
    if !allowed {
        return Err("Only folders, pictures and log files can be opened from here.".into());
    }
    platform::open_path(&p.to_string_lossy())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    version: String,
    settings_path: String,
    log_path: String,
    default_save_dir: String,
    platform: String,
    monitors: usize,
}

#[tauri::command]
fn app_info(app: AppHandle) -> AppInfo {
    let st = state(&app);
    AppInfo {
        version: app.package_info().version.to_string(),
        settings_path: st.settings_path.to_string_lossy().to_string(),
        log_path: st.log_path.to_string_lossy().to_string(),
        default_save_dir: platform::default_save_dir().to_string_lossy().to_string(),
        platform: std::env::consts::OS.to_string(),
        monitors: app.available_monitors().map(|m| m.len()).unwrap_or(0),
    }
}

#[tauri::command]
fn shortcut_errors(app: AppHandle) -> Vec<String> {
    lock(&state(&app).shortcut_errors).clone()
}

/// Check one accelerator without registering it.
#[tauri::command]
fn check_shortcut(accel: String) -> Result<(), String> {
    if accel.trim().is_empty() {
        return Ok(());
    }
    normalize_accelerator(&accel).parse::<Shortcut>().map(|_| ()).map_err(|e| e.to_string())
}

/// Pause global shortcuts while the settings page records a new one.
#[tauri::command]
fn suspend_shortcuts(app: AppHandle, suspend: bool) {
    if suspend {
        let _ = app.global_shortcut().unregister_all();
    } else {
        register_shortcuts(&app);
    }
}

// ---------------------------------------------------------------- tray

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "showToolbar", "Show toolbar", true, None::<&str>)?;
    let draw = CheckMenuItem::with_id(app, "draw", "Draw on screen", true, false, None::<&str>)?;
    let highlight = CheckMenuItem::with_id(app, "highlight", "Highlight pointer", true, false, None::<&str>)?;
    let spotlight = CheckMenuItem::with_id(app, "spotlight", "Spotlight", true, false, None::<&str>)?;
    let magnifier = CheckMenuItem::with_id(app, "magnifier", "Magnifier", true, false, None::<&str>)?;
    let keystrokes = CheckMenuItem::with_id(app, "keystrokes", "Show keystrokes", true, false, None::<&str>)?;
    let whiteboard = MenuItem::with_id(app, "whiteboard", "Whiteboard", true, None::<&str>)?;
    let settings_item = MenuItem::with_id(app, "settings", "Settings...", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit Lecture Pointer", true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(
        app,
        &[&show, &draw, &sep1, &highlight, &spotlight, &magnifier, &keystrokes, &whiteboard, &sep2, &settings_item, &quit_item],
    )?;
    *lock(&state(app).tray) = Some(TrayChecks { draw, highlight, spotlight, magnifier, keystrokes });
    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("Lecture Pointer, by Khairullah Ibrahim Khail")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, ev| spawn_action(app, ev.id().as_ref()))
        .on_tray_icon_event(|tray, ev| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                spawn_action(tray.app_handle(), "toolbar");
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

// ---------------------------------------------------------------- run

/// Browser engine options, the same for every window (WebView2 needs that).
/// Besides the usual Tauri ones: turning off DirectComposition makes each frame
/// of a full-screen see-through window about 2.5 times cheaper (measured on an
/// Intel HD 5500 at 2560 x 1440), and the overlay stays properly see-through.
const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --disable-direct-composition";

fn create_toolbar(app: &AppHandle, show: bool) -> tauri::Result<()> {
    let tb = WebviewWindowBuilder::new(app, "toolbar", WebviewUrl::App("toolbar.html".into()))
        .additional_browser_args(BROWSER_ARGS)
        .title("Lecture Pointer")
        .transparent(true)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .shadow(false)
        .focused(false)
        .focusable(false)
        .visible(false)
        .inner_size(900.0, 128.0)
        .build()?;
    let saved = lock(&state(app).settings).general.toolbar_pos.filter(|p| on_some_screen(&tb, *p));
    if let Some(p) = saved.map(|p| PhysicalPosition::new(p[0], p[1])).or_else(|| toolbar_home(&tb)) {
        *lock(&state(app).toolbar_placed) = Some(Instant::now());
        let _ = tb.set_position(p);
    }
    let h = app.clone();
    tb.on_window_event(move |e| match e {
        tauri::WindowEvent::Moved(p) => toolbar_moved(&h, *p),
        tauri::WindowEvent::Resized(_) => {
            toolbar_restored(&h);
            place_toolbar(&h);
        }
        _ => {}
    });
    if show {
        set_toolbar(app, true);
    } else {
        memory_low_later(&tb, |t| !toolbar_shown(t));
    }
    Ok(())
}

pub fn run() {
    let background = std::env::args().any(|a| a == "--background");
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            // A second launch: run its --action(s), or just bring the toolbar back.
            let actions = cli_actions(&args);
            if actions.is_empty() {
                spawn_action(app, "showToolbar");
            }
            let app = app.clone();
            tauri::async_runtime::spawn_blocking(move || {
                for a in actions {
                    action(&app, &a);
                    std::thread::sleep(Duration::from_millis(60));
                }
            });
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--background"]),
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() != ShortcutState::Pressed {
                        return;
                    }
                    let name = lock(&state(app).shortcuts)
                        .iter()
                        .find(|(id, _)| *id == shortcut.id())
                        .map(|(_, n)| n.clone());
                    if let Some(name) = name {
                        spawn_action(app, &name);
                    }
                })
                .build(),
        )
        .setup(move |app| {
            let handle = app.handle().clone();
            let config_dir = app.path().app_config_dir().unwrap_or_else(|_| PathBuf::from("."));
            let log_dir = app.path().app_log_dir().unwrap_or_else(|_| config_dir.clone());
            let log_path = logger::init(&log_dir);
            let settings_path = config_dir.join("settings.json");
            let s = settings::load(&settings_path);
            log::info!("Lecture Pointer {} starting", app.package_info().version);
            let show_toolbar = s.general.show_toolbar_on_start && !background;
            app.manage(AppState {
                settings: Mutex::new(s),
                settings_path,
                log_path,
                rt: Mutex::new(Runtime::default()),
                undo: Mutex::new(Vec::new()),
                redo: Mutex::new(Vec::new()),
                content: Mutex::new(HashSet::new()),
                click_through: Mutex::new(std::collections::HashMap::new()),
                prev_fg: AtomicIsize::new(0),
                shortcuts: Mutex::new(Vec::new()),
                shortcut_errors: Mutex::new(Vec::new()),
                tray: Mutex::new(None),
                shortcuts_only: AtomicBool::new(false),
                reset_keys: AtomicBool::new(false),
                busy: AtomicBool::new(false),
                toolbar_moves: AtomicU64::new(0),
                toolbar_placed: Mutex::new(None),
                settings_writer: Mutex::new(()),
            });
            ensure_overlays(&handle);
            if let Err(e) = build_tray(&handle) {
                log::error!("tray: {e}");
            }
            create_toolbar(&handle, show_toolbar)?;
            register_shortcuts(&handle);
            start_input_pump(handle.clone());
            sync(&handle);
            let first: Vec<String> = cli_actions(&std::env::args().collect::<Vec<_>>());
            if !first.is_empty() {
                let h = handle.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    std::thread::sleep(Duration::from_millis(900)); // let the windows load
                    for a in first {
                        action(&h, &a);
                    }
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            get_defaults,
            patch_settings,
            reset_settings,
            get_runtime,
            cursor_pos,
            run_action,
            history_push,
            content_changed,
            timer_start,
            timer_pause,
            timer_stop,
            open_path,
            app_info,
            shortcut_errors,
            check_shortcut,
            suspend_shortcuts,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Lecture Pointer");

    app.run(|app, event| match event {
        RunEvent::ExitRequested { api, code, .. } => {
            // Closing the settings window must not quit the app.
            if code.is_none() {
                api.prevent_exit();
            }
        }
        RunEvent::Exit => {
            platform::shutdown();
            let _ = app;
        }
        _ => {}
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accelerators_parse() {
        for a in ["Ctrl+Shift+1", "Ctrl+Shift+0", "Ctrl+Shift+F12", "Alt+F5", "Win+Shift+D", "ctrl+alt+k"] {
            let n = normalize_accelerator(a);
            assert!(n.parse::<Shortcut>().is_ok(), "{a} -> {n} should parse");
        }
        assert!(normalize_accelerator("Ctrl+Banana").parse::<Shortcut>().is_err());
    }

    #[test]
    fn cli_actions_are_parsed_and_filtered() {
        let args: Vec<String> = ["app.exe", "--action", "highlight", "--action=spotlight", "--action", "format-c", "--action", "tool:rect", "--action", "tool:nope", "--background"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(cli_actions(&args), vec!["highlight".to_string(), "spotlight".to_string(), "tool:rect".to_string()]);
        assert!(cli_actions(&["x".to_string(), "--action".to_string()]).is_empty());
    }

    #[test]
    fn default_shortcuts_are_unique_and_valid() {
        let s = Settings::default();
        let mut ids = HashSet::new();
        for (_, a) in s.shortcuts.pairs() {
            if a.is_empty() {
                continue;
            }
            let sc: Shortcut = normalize_accelerator(&a).parse().unwrap();
            assert!(ids.insert(sc.id()), "duplicate default shortcut {a}");
        }
    }
}
