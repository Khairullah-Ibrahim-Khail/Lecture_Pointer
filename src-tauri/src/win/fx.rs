//! Puts the pointer effects (`crate::effects`) on screen.
//!
//! Every effect is a small see-through window that ignores the mouse: the
//! highlight, each click ring, the trail (sized to fit the trail each frame),
//! the spotlight (one plain dim window over the screen with a square cut out
//! where its soft clear middle sits) and the two crosshair lines. Moving a small window is nearly free for Windows,
//! while repainting a full-screen web page for every pointer move used most of
//! a CPU core and slowed whole computers during video calls.
//!
//! One thread owns these windows. It wakes when the mouse moves (the input
//! hook calls `wake`) or while something animates, updates everything once
//! per screen refresh, and sleeps when nothing changes.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{GetCurrentThreadId, INFINITE};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::effects::shapes::{self, Image};
use crate::effects::trail::Trail;
use crate::effects::{FxConfig, Rgb};

struct Shared {
    cfg: FxConfig,
    dirty: bool,
    clicks: Vec<(i32, i32, u8)>,
    hidden: bool,
    quit: bool,
}

static SHARED: Mutex<Shared> = Mutex::new(Shared {
    cfg: FxConfig { halo: None, clicks: None, spot: None, cross: None, trail: None },
    dirty: false,
    clicks: Vec::new(),
    hidden: false,
    quit: false,
});
static THREAD_ID: AtomicU32 = AtomicU32::new(0);
static STARTED: AtomicBool = AtomicBool::new(false);
static WAKE_PENDING: AtomicBool = AtomicBool::new(false);
/// The effect windows from bottom to top, for `raise`.
static STACK: Mutex<Vec<isize>> = Mutex::new(Vec::new());

const WM_APP_WAKE: u32 = WM_APP + 21;
const RINGS: usize = 6;
/// Keep updating this long after the last pointer move (catches the final position).
const SETTLE: Duration = Duration::from_millis(250);

fn shared() -> std::sync::MutexGuard<'static, Shared> {
    SHARED.lock().unwrap_or_else(|e| e.into_inner())
}

/// Show the effects the settings ask for.
pub fn apply(cfg: FxConfig) {
    let any = cfg.any();
    {
        let mut s = shared();
        if s.cfg == cfg {
            return;
        }
        s.cfg = cfg;
        s.dirty = true;
    }
    if any && !STARTED.swap(true, Ordering::SeqCst) {
        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<()>();
        let spawned = std::thread::Builder::new().name("pointer-effects".into()).spawn(move || unsafe { run(ready_tx) });
        if spawned.is_err() {
            STARTED.store(false, Ordering::SeqCst);
            log::error!("effects: could not start the effects thread");
            return;
        }
        // Wait until the windows exist, so the caller can put the toolbar above them.
        let _ = ready_rx.recv_timeout(Duration::from_secs(2));
    }
    wake();
}

/// The mouse moved (or something else changed): draw a frame soon.
pub fn wake() {
    let tid = THREAD_ID.load(Ordering::Acquire);
    if tid != 0 && !WAKE_PENDING.swap(true, Ordering::AcqRel) {
        unsafe {
            let _ = PostThreadMessageW(tid, WM_APP_WAKE, WPARAM(0), LPARAM(0));
        }
    }
}

/// A mouse button went down at (x, y): 0 = left, 1 = right, 2 = middle.
pub fn click(x: i32, y: i32, button: u8) {
    {
        let mut s = shared();
        if s.cfg.clicks.is_none() {
            return;
        }
        if s.clicks.len() < 8 {
            s.clicks.push((x, y, button));
        }
    }
    wake();
}

/// Hide every effect for a moment (while the screen is captured).
pub fn set_hidden(hidden: bool) {
    shared().hidden = hidden;
    wake();
}

/// Put the effect windows at the top of the always-on-top windows, in their
/// own order. Call this before raising the toolbar, so it stays above them.
pub fn raise() {
    let stack = STACK.lock().map(|s| s.clone()).unwrap_or_default();
    for h in stack {
        unsafe {
            let _ = SetWindowPos(HWND(h as *mut _), Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
}

pub fn stop() {
    shared().quit = true;
    let tid = THREAD_ID.load(Ordering::Acquire);
    if tid != 0 {
        unsafe {
            let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}

// ---------------------------------------------------------------- windows

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        // Plain windows (spotlight dim, crosshair lines) are filled with their colour.
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            let color = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as u32;
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let brush = CreateSolidBrush(COLORREF(color));
            FillRect(dc, &rc, brush);
            let _ = DeleteObject(brush.into());
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// A 32-bit top-down bitmap the size of a window's picture (or bigger).
struct Surface {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    w: i32,
    h: i32,
}

impl Surface {
    unsafe fn new(w: i32, h: i32) -> Option<Surface> {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        ReleaseDC(None, screen);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let Ok(bmp) = CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = DeleteDC(dc);
            return None;
        };
        let old = SelectObject(dc, bmp.into());
        Some(Surface { dc, bmp, old, bits: bits as *mut u8, w, h })
    }

    fn bytes(&mut self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.bits, (self.w * self.h * 4) as usize) }
    }

    /// Copy a picture into the top-left corner.
    fn put(&mut self, img: &Image) {
        let stride = self.w as usize;
        let buf = self.bytes();
        for y in 0..img.h as usize {
            let row = &img.px[y * img.w as usize..(y + 1) * img.w as usize];
            let out = &mut buf[y * stride * 4..(y * stride + img.w as usize) * 4];
            for (o, p) in out.chunks_exact_mut(4).zip(row) {
                o.copy_from_slice(&p.to_le_bytes());
            }
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// Make sure `surf` is at least w x h (with room to grow, so it is rarely remade).
unsafe fn fit(surf: &mut Option<Surface>, w: i32, h: i32) -> Option<&mut Surface> {
    let ok = surf.as_ref().is_some_and(|s| s.w >= w && s.h >= h);
    if !ok {
        let (cw, ch) = surf.as_ref().map(|s| (s.w, s.h)).unwrap_or((0, 0));
        let nw = if w > cw { w + w / 4 + 16 } else { cw };
        let nh = if h > ch { h + h / 4 + 16 } else { ch };
        *surf = None;
        *surf = Surface::new(nw, nh);
    }
    surf.as_mut()
}

/// One effect window and what we last told Windows about it.
#[derive(Clone, Copy)]
struct Win {
    hwnd: HWND,
    shown: bool,
}

impl Win {
    unsafe fn hide(&mut self) {
        if self.shown {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
            self.shown = false;
        }
    }
    /// Give a per-pixel window its picture and place it, in one step.
    unsafe fn update(&mut self, surf: &Surface, x: i32, y: i32, w: i32, h: i32) {
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let dst = POINT { x, y };
        let size = SIZE { cx: w, cy: h };
        let src = POINT { x: 0, y: 0 };
        let _ = UpdateLayeredWindow(self.hwnd, None, Some(&dst), Some(&size), Some(surf.dc), Some(&src), COLORREF(0), Some(&blend), ULW_ALPHA);
        if !self.shown {
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            self.shown = true;
        }
    }
}

/// A plain window filled with one colour at one opacity.
unsafe fn set_plain(win: &Win, rgb: Rgb, alpha: u8) {
    let color = (rgb[2] as u32) << 16 | (rgb[1] as u32) << 8 | rgb[0] as u32;
    SetWindowLongPtrW(win.hwnd, GWLP_USERDATA, color as isize);
    let _ = SetLayeredWindowAttributes(win.hwnd, COLORREF(0), alpha, LWA_ALPHA);
    let _ = InvalidateRect(Some(win.hwnd), None, false);
}

struct Ring {
    win: Win,
    surf: Option<Surface>,
    start: Option<Instant>,
    at: (i32, i32),
    color: Rgb,
    scale: f32,
}

#[derive(Clone, Copy, PartialEq)]
struct Monitor {
    handle: isize,
    rect: RECT,
    scale: f32,
}

fn monitor_at(x: i32, y: i32) -> Monitor {
    unsafe {
        let h = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(h, &mut mi);
        let (mut dx, mut dy) = (96u32, 96u32);
        let scale = if GetDpiForMonitor(h, MDT_EFFECTIVE_DPI, &mut dx, &mut dy).is_ok() { dx as f32 / 96.0 } else { 1.0 };
        Monitor { handle: h.0 as isize, rect: mi.rcMonitor, scale }
    }
}

/// How busy the next frames are.
#[derive(PartialEq)]
enum Pace {
    /// Nothing changes: sleep until woken.
    Idle,
    /// Only slow animations (a resting flame, a pulse): about 30 frames a second.
    Calm,
    /// The pointer is moving: every screen refresh.
    Smooth,
}

struct Fx {
    cfg: FxConfig,
    hidden: bool,
    t0: Instant,
    pos: (i32, i32),
    last_move: Instant,
    mon: Monitor,
    /// Place everything on the next frame even if the pointer did not move.
    force: bool,

    halo: Win,
    halo_surf: Option<Surface>,
    halo_half: i32,
    /// Scale the highlight picture was made for (0 = needs remaking).
    halo_scale: f32,

    hole: Win,
    hole_surf: Option<Surface>,
    hole_half: i32,
    hole_scale: f32,
    /// The dim part of the spotlight: covers the screen the pointer is on, painted
    /// once; each frame only its cut-out (window region) moves.
    dim: Win,
    dim_rect: RECT,

    cross: [Win; 2],

    rings: Vec<Ring>,

    trail: Option<Trail>,
    trail_win: Win,
    trail_surf: Option<Surface>,
}

unsafe fn make_window(hinst: HINSTANCE, class: windows::core::PCWSTR) -> Option<Win> {
    let hwnd = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        class,
        w!("Lecture Pointer effect"),
        WS_POPUP,
        0,
        0,
        1,
        1,
        None,
        None,
        Some(hinst),
        None,
    )
    .ok()?;
    Some(Win { hwnd, shown: false })
}

impl Fx {
    unsafe fn new() -> Option<Fx> {
        let hinst = HINSTANCE(GetModuleHandleW(None).ok()?.0);
        let class = w!("LecturePointerEffect");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(proc),
            hInstance: hinst,
            lpszClassName: class,
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let mk = || make_window(hinst, class);
        // Created bottom to top: spotlight, crosshair, trail, click rings, highlight.
        let dim = mk()?;
        let hole = mk()?;
        let cross = [mk()?, mk()?];
        let trail_win = mk()?;
        let mut rings = Vec::new();
        for _ in 0..RINGS {
            rings.push(Ring { win: mk()?, surf: None, start: None, at: (0, 0), color: [0, 0, 0], scale: 1.0 });
        }
        let halo = mk()?;
        let mut stack: Vec<isize> = vec![dim.hwnd.0 as isize, hole.hwnd.0 as isize];
        stack.extend(cross.iter().map(|w| w.hwnd.0 as isize));
        stack.push(trail_win.hwnd.0 as isize);
        stack.extend(rings.iter().map(|r| r.win.hwnd.0 as isize));
        stack.push(halo.hwnd.0 as isize);
        if let Ok(mut s) = STACK.lock() {
            *s = stack;
        }
        let now = Instant::now();
        Some(Fx {
            cfg: FxConfig::default(),
            hidden: false,
            t0: now,
            pos: (i32::MIN, i32::MIN),
            last_move: now,
            mon: monitor_at(0, 0),
            force: true,
            halo,
            halo_surf: None,
            halo_half: 0,
            halo_scale: 0.0,
            hole,
            hole_surf: None,
            hole_half: 0,
            hole_scale: 0.0,
            dim,
            dim_rect: RECT::default(),
            cross,
            rings,
            trail: None,
            trail_win,
            trail_surf: None,
        })
    }

    unsafe fn hide_all(&mut self) {
        // Remade (and shown) again on the next frame that needs them.
        self.halo_scale = 0.0;
        self.hole_scale = 0.0;
        self.halo.hide();
        self.hole.hide();
        self.dim.hide();
        self.dim_rect = RECT::default();
        for w in &mut self.cross {
            w.hide();
        }
        for r in &mut self.rings {
            r.win.hide();
            r.start = None;
        }
        self.trail_win.hide();
        if let Some(t) = &mut self.trail {
            t.clear();
        }
    }

    unsafe fn configure(&mut self, cfg: FxConfig) {
        if cfg.halo != self.cfg.halo {
            self.halo_scale = 0.0;
            if cfg.halo.is_none() {
                self.halo.hide();
                self.halo_surf = None;
            }
        }
        if cfg.spot != self.cfg.spot {
            self.hole_scale = 0.0;
            match &cfg.spot {
                None => {
                    self.hole.hide();
                    self.hole_surf = None;
                    self.dim.hide();
                    self.dim_rect = RECT::default();
                }
                Some(sp) => {
                    let a8 = (sp.dim.clamp(0.0, 1.0) * 255.0).round() as u8;
                    set_plain(&self.dim, sp.color, a8);
                }
            }
        }
        if cfg.cross != self.cfg.cross {
            match cfg.cross {
                None => {
                    for w in &mut self.cross {
                        w.hide();
                    }
                }
                Some(c) => {
                    for w in &self.cross {
                        set_plain(w, c, 217); // 85 % opacity, as before
                    }
                }
            }
        }
        if cfg.clicks.is_none() {
            for r in &mut self.rings {
                r.win.hide();
                r.start = None;
                r.surf = None;
            }
        }
        match &cfg.trail {
            Some(o) => match &mut self.trail {
                Some(t) => t.set_options(o.clone()),
                None => self.trail = Some(Trail::new(o.clone(), self.t0.elapsed().as_nanos() as u64)),
            },
            None => {
                self.trail = None;
                self.trail_win.hide();
                self.trail_surf = None;
            }
        }
        self.cfg = cfg;
        self.force = true;
    }

    /// Draw one frame and say how soon the next one is needed.
    unsafe fn frame(&mut self) -> Pace {
        let (cfg, clicks, hidden) = {
            let mut s = shared();
            let cfg = s.dirty.then(|| s.cfg.clone());
            s.dirty = false;
            (cfg, std::mem::take(&mut s.clicks), s.hidden)
        };
        if let Some(c) = cfg {
            self.configure(c);
        }
        if hidden != self.hidden {
            self.hidden = hidden;
            self.force = true;
            if hidden {
                self.hide_all();
            }
        }
        if self.hidden {
            return Pace::Idle;
        }
        let now = Instant::now();
        let ms = (now - self.t0).as_secs_f64() * 1000.0;
        let mut p = POINT::default();
        let moved = if GetCursorPos(&mut p).is_ok() && (p.x, p.y) != self.pos {
            self.pos = (p.x, p.y);
            self.last_move = now;
            true
        } else {
            false
        };
        let (x, y) = self.pos;
        let mon = if moved || self.force { monitor_at(x, y) } else { self.mon };
        if mon != self.mon {
            self.mon = mon;
            self.force = true;
        }
        let s = mon.scale;
        let place = moved || self.force;
        let mut moves: Vec<(HWND, i32, i32, i32, i32, SET_WINDOW_POS_FLAGS)> = Vec::new();
        let mut busy = false;

        // Highlight.
        if let Some(h) = self.cfg.halo.clone() {
            let animates = shapes::halo_animates(&h);
            if animates || self.halo_scale != s {
                let img = shapes::halo(&h, s, (ms / 1000.0) as f32);
                self.halo_half = img.w / 2;
                self.halo_scale = s;
                if let Some(surf) = fit(&mut self.halo_surf, img.w, img.h) {
                    surf.put(&img);
                    let hh = self.halo_half;
                    self.halo.update(surf, x - hh, y - hh, img.w, img.h);
                }
            } else if place {
                let hh = self.halo_half;
                moves.push((self.halo.hwnd, x - hh, y - hh, 0, 0, SWP_NOSIZE));
            }
            busy |= animates;
        }

        // Spotlight: a dim window over the screen with a square cut out, and the
        // soft clear middle in that square.
        let mut cut: Option<RECT> = None;
        if let Some(sp) = self.cfg.spot.clone() {
            if self.hole_scale != s {
                let (img, _) = shapes::spot_hole(&sp, s);
                self.hole_half = img.w / 2;
                self.hole_scale = s;
                if let Some(surf) = fit(&mut self.hole_surf, img.w, img.h) {
                    surf.put(&img);
                    let hh = self.hole_half;
                    self.hole.update(surf, x - hh, y - hh, img.w, img.h);
                }
            }
            if place {
                let r = self.hole_half;
                let m = mon.rect;
                moves.push((self.hole.hwnd, x - r, y - r, 0, 0, SWP_NOSIZE));
                if self.dim_rect != m || !self.dim.shown {
                    moves.push((self.dim.hwnd, m.left, m.top, m.right - m.left, m.bottom - m.top, SWP_SHOWWINDOW));
                    self.dim.shown = true;
                    self.dim_rect = m;
                }
                cut = Some(RECT { left: x - r - m.left, top: y - r - m.top, right: x + r - m.left, bottom: y + r - m.top });
            }
        }

        // Crosshair: two lines across the screen the pointer is on.
        if self.cfg.cross.is_some() && place {
            let t = shapes::cross_width(s);
            let m = mon.rect;
            let lines = [(m.left, y - t / 2, m.right - m.left, t), (x - t / 2, m.top, t, m.bottom - m.top)];
            for (w, (l, tp, cw, ch)) in self.cross.iter_mut().zip(lines) {
                moves.push((w.hwnd, l, tp, cw, ch, SWP_SHOWWINDOW | SWP_NOCOPYBITS));
                w.shown = true;
            }
        }

        // Move everything that only moves in one batch, so it all lands in the same screen refresh.
        if !moves.is_empty() {
            if let Ok(mut dwp) = BeginDeferWindowPos(moves.len() as i32) {
                for (hwnd, l, t, w, h, flags) in moves {
                    match DeferWindowPos(dwp, hwnd, None, l, t, w, h, flags | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER) {
                        Ok(d) => dwp = d,
                        Err(_) => break,
                    }
                }
                let _ = EndDeferWindowPos(dwp);
            }
        }
        // Move the spotlight's cut-out together with its clear middle.
        if let Some(c) = cut {
            let m = self.dim_rect;
            let rgn = CreateRectRgn(0, 0, m.right - m.left, m.bottom - m.top);
            let hole = CreateRectRgn(c.left, c.top, c.right, c.bottom);
            CombineRgn(Some(rgn), Some(rgn), Some(hole), RGN_DIFF);
            let _ = DeleteObject(hole.into());
            // On success Windows owns the region.
            if SetWindowRgn(self.dim.hwnd, Some(rgn), false) == 0 {
                let _ = DeleteObject(rgn.into());
            }
        }

        // Click rings.
        if let Some(cr) = self.cfg.clicks.clone() {
            for (cx, cy, button) in clicks {
                let slot = (0..self.rings.len())
                    .min_by_key(|&i| self.rings[i].start.map(|t| u128::MAX - t.elapsed().as_nanos()).unwrap_or(0))
                    .unwrap_or(0);
                let r = &mut self.rings[slot];
                r.start = Some(now);
                r.at = (cx, cy);
                r.color = cr.colors[(button as usize).min(2)];
                r.scale = monitor_at(cx, cy).scale;
            }
            for r in &mut self.rings {
                let Some(start) = r.start else { continue };
                let t = (now - start).as_secs_f32() * 1000.0;
                match shapes::click_ring(r.color, cr.size, r.scale, t) {
                    Some(img) => {
                        if let Some(surf) = fit(&mut r.surf, img.w, img.h) {
                            surf.put(&img);
                            r.win.update(surf, r.at.0 - img.w / 2, r.at.1 - img.h / 2, img.w, img.h);
                        }
                        busy = true;
                    }
                    None => {
                        r.start = None;
                        r.win.hide();
                    }
                }
            }
        }

        // Trail: the window is just big enough for what is drawn this frame.
        if let Some(trail) = &mut self.trail {
            if moved {
                trail.move_to(x as f32, y as f32, ms, s);
            }
            busy |= trail.step(ms);
            match trail.prepare(ms) {
                Some([l, t, r, b]) => {
                    let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
                    let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
                    let (l, t) = (l.max(vx), t.max(vy));
                    let r = r.min(vx + GetSystemMetrics(SM_CXVIRTUALSCREEN));
                    let b = b.min(vy + GetSystemMetrics(SM_CYVIRTUALSCREEN));
                    let (w, h) = (r - l, b - t);
                    if w > 0 && h > 0 {
                        if let Some(surf) = fit(&mut self.trail_surf, w, h) {
                            let stride = surf.w as usize;
                            let buf = surf.bytes();
                            for row in 0..h as usize {
                                buf[row * stride * 4..(row * stride + w as usize) * 4].fill(0);
                            }
                            trail.render(&mut buf[..stride * h as usize * 4], stride, h as usize, l, t);
                            self.trail_win.update(surf, l, t, w, h);
                        }
                    } else {
                        self.trail_win.hide();
                    }
                }
                None => self.trail_win.hide(),
            }
        }

        self.force = false;
        if now - self.last_move < SETTLE {
            Pace::Smooth
        } else if busy {
            Pace::Calm
        } else {
            Pace::Idle
        }
    }
}

/// Handle waiting window messages. Returns false when the thread should end.
unsafe fn pump() -> bool {
    let mut msg = MSG::default();
    while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
        match msg.message {
            WM_QUIT => return false,
            WM_APP_WAKE if msg.hwnd.0.is_null() => WAKE_PENDING.store(false, Ordering::Release),
            _ => {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
    true
}

/// Wait for the next screen refresh (falls back to a 60 Hz timer).
fn next_refresh() {
    let t = Instant::now();
    let ok = unsafe { DwmFlush().is_ok() };
    let took = t.elapsed();
    if !ok || took < Duration::from_millis(3) {
        std::thread::sleep(Duration::from_millis(16).saturating_sub(took));
    }
}

unsafe fn run(ready: std::sync::mpsc::Sender<()>) {
    // Make the message queue before anyone posts to it.
    let mut msg = MSG::default();
    let _ = PeekMessageW(&mut msg, None, WM_USER, WM_USER, PM_NOREMOVE);
    let fx = Fx::new();
    THREAD_ID.store(GetCurrentThreadId(), Ordering::Release);
    let _ = ready.send(());
    let Some(mut fx) = fx else {
        log::error!("effects: could not create the effect windows");
        THREAD_ID.store(0, Ordering::Release);
        STARTED.store(false, Ordering::SeqCst);
        return;
    };
    loop {
        if !pump() || shared().quit {
            break;
        }
        let pace = fx.frame();
        // Paint plain windows that just changed size before the screen refreshes.
        if !pump() {
            break;
        }
        match pace {
            Pace::Smooth => next_refresh(),
            Pace::Calm => {
                next_refresh();
                next_refresh();
            }
            Pace::Idle => {
                let _ = MsgWaitForMultipleObjects(None, false, INFINITE, QS_ALLINPUT);
            }
        }
    }
    fx.hide_all();
    THREAD_ID.store(0, Ordering::Release);
}
