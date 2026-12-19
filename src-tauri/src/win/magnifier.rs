//! A live magnifying lens that follows the mouse, built on the Windows
//! Magnification API. It runs on its own thread with a 60 fps timer that is
//! active only while the lens is switched on. The lens window ignores the
//! mouse, so clicks go to whatever is under it.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;

use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Magnification::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LensConfig {
    pub enabled: bool,
    pub zoom: f32,
    /// Logical (96-dpi) pixels; scaled to the monitor under the mouse.
    pub width: f32,
    pub height: f32,
    pub round: bool,
    /// 0x00BBGGRR
    pub border_color: u32,
    pub border: f32,
}

static CONFIG: Mutex<LensConfig> = Mutex::new(LensConfig {
    enabled: false,
    zoom: 2.0,
    width: 460.0,
    height: 290.0,
    round: false,
    border_color: 0x00FF840A,
    border: 3.0,
});
static THREAD_ID: AtomicU32 = AtomicU32::new(0);
static STARTED: AtomicBool = AtomicBool::new(false);
static BORDER_RGB: AtomicU32 = AtomicU32::new(0x00FF840A);

const WM_APP_APPLY: u32 = WM_APP + 7;
const TIMER_ID: usize = 1;

/// "#rrggbb" to COLORREF.
pub fn colorref(hex: &str) -> u32 {
    let h = hex.trim_start_matches('#');
    let h = if h.len() == 3 { h.chars().flat_map(|c| [c, c]).collect::<String>() } else { h.chars().take(6).collect() };
    let v = u32::from_str_radix(&h, 16).unwrap_or(0x0A84FF);
    let (r, g, b) = ((v >> 16) & 0xFF, (v >> 8) & 0xFF, v & 0xFF);
    (b << 16) | (g << 8) | r
}

pub fn apply(cfg: LensConfig) {
    if let Ok(mut c) = CONFIG.lock() {
        *c = cfg;
    }
    BORDER_RGB.store(cfg.border_color, Ordering::SeqCst);
    if cfg.enabled && !STARTED.swap(true, Ordering::SeqCst) {
        std::thread::Builder::new()
            .name("magnifier".into())
            .spawn(|| unsafe { lens_thread() })
            .expect("spawn magnifier thread");
        return; // the new thread applies the config when it is ready
    }
    let tid = THREAD_ID.load(Ordering::SeqCst);
    if tid != 0 {
        unsafe {
            let _ = PostThreadMessageW(tid, WM_APP_APPLY, WPARAM(0), LPARAM(0));
        }
    }
}

unsafe extern "system" fn host_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => {
            let dc = HDC(wparam.0 as *mut _);
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let brush = CreateSolidBrush(COLORREF(BORDER_RGB.load(Ordering::SeqCst)));
            FillRect(dc, &rc, brush);
            let _ = DeleteObject(brush.into());
            LRESULT(1)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

struct Lens {
    host: HWND,
    mag: HWND,
    /// Current physical size and settings, to skip work when unchanged.
    size: (i32, i32),
    shape: (bool, i32),
    zoom: f32,
    on: bool,
}

fn monitor_scale(x: i32, y: i32) -> f32 {
    unsafe {
        let mon = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let (mut dx, mut dy) = (96u32, 96u32);
        if GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy).is_ok() {
            dx as f32 / 96.0
        } else {
            1.0
        }
    }
}

impl Lens {
    unsafe fn tick(&mut self) {
        let cfg = CONFIG.lock().map(|c| *c).unwrap_or_else(|e| *e.into_inner());
        if !cfg.enabled {
            return;
        }
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let scale = monitor_scale(p.x, p.y);
        let w = (cfg.width * scale).round().max(60.0) as i32;
        let h = (cfg.height * scale).round().max(40.0) as i32;
        let border = (cfg.border * scale).round().max(0.0) as i32;

        if self.size != (w, h) || self.shape != (cfg.round, border) {
            self.size = (w, h);
            self.shape = (cfg.round, border);
            let _ = SetWindowPos(self.mag, None, border, border, w - 2 * border, h - 2 * border, SWP_NOZORDER | SWP_NOACTIVATE);
            if cfg.round {
                let _ = SetWindowRgn(self.host, Some(CreateEllipticRgn(0, 0, w + 1, h + 1)), true);
                let _ = SetWindowRgn(
                    self.mag,
                    Some(CreateEllipticRgn(0, 0, w - 2 * border + 1, h - 2 * border + 1)),
                    true,
                );
            } else {
                let _ = SetWindowRgn(self.host, None, true);
                let _ = SetWindowRgn(self.mag, None, true);
            }
            let _ = InvalidateRect(Some(self.host), None, true);
        }
        if self.zoom != cfg.zoom {
            self.zoom = cfg.zoom;
            let z = cfg.zoom;
            let mut m = MAGTRANSFORM { v: [z, 0.0, 0.0, 0.0, z, 0.0, 0.0, 0.0, 1.0] };
            let _ = MagSetWindowTransform(self.mag, &mut m);
        }

        // Lens centred on the pointer, kept on the virtual screen.
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        let x = p.x - w / 2;
        let y = p.y - h / 2;
        let _ = SetWindowPos(self.host, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);

        let inner_w = (w - 2 * border).max(1) as f32;
        let inner_h = (h - 2 * border).max(1) as f32;
        let sw = (inner_w / cfg.zoom).round() as i32;
        let sh = (inner_h / cfg.zoom).round() as i32;
        let sx = (p.x - sw / 2).clamp(vx, (vx + vw - sw).max(vx));
        let sy = (p.y - sh / 2).clamp(vy, (vy + vh - sh).max(vy));
        let _ = MagSetWindowSource(self.mag, RECT { left: sx, top: sy, right: sx + sw, bottom: sy + sh });
        let _ = InvalidateRect(Some(self.mag), None, false);
    }

    unsafe fn apply(&mut self) {
        let cfg = CONFIG.lock().map(|c| *c).unwrap_or_else(|e| *e.into_inner());
        if cfg.enabled && !self.on {
            self.on = true;
            self.size = (0, 0);
            self.tick();
            let _ = ShowWindow(self.host, SW_SHOWNOACTIVATE);
            let _ = SetTimer(None, TIMER_ID, 15, None);
        } else if !cfg.enabled && self.on {
            self.on = false;
            let _ = KillTimer(None, TIMER_ID);
            let _ = ShowWindow(self.host, SW_HIDE);
        } else if cfg.enabled {
            self.size = (0, 0);
            let _ = InvalidateRect(Some(self.host), None, true);
            self.tick();
        }
    }
}

unsafe fn lens_thread() {
    let mut msg = MSG::default();
    let _ = PeekMessageW(&mut msg, None, WM_USER, WM_USER, PM_NOREMOVE);
    if !MagInitialize().as_bool() {
        log::error!("magnifier: MagInitialize failed");
        STARTED.store(false, Ordering::SeqCst);
        return;
    }
    let hinst = match GetModuleHandleW(None) {
        Ok(m) => HINSTANCE(m.0),
        Err(_) => return,
    };
    let class = w!("LecturePointerLens");
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(host_proc),
        hInstance: hinst,
        lpszClassName: class,
        hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
        ..Default::default()
    };
    RegisterClassExW(&wc);
    let host = match CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        class,
        w!("Lecture Pointer magnifier"),
        WS_POPUP,
        0,
        0,
        460,
        290,
        None,
        None,
        Some(hinst),
        None,
    ) {
        Ok(h) => h,
        Err(e) => {
            log::error!("magnifier: could not create the lens window: {e}");
            return;
        }
    };
    let _ = SetLayeredWindowAttributes(host, COLORREF(0), 255, LWA_ALPHA);
    let mag = match CreateWindowExW(
        WINDOW_EX_STYLE(0),
        WC_MAGNIFIER,
        w!("lens"),
        WS_CHILD | WS_VISIBLE | WINDOW_STYLE(MS_SHOWMAGNIFIEDCURSOR as u32),
        3,
        3,
        454,
        284,
        Some(host),
        None,
        Some(hinst),
        None,
    ) {
        Ok(h) => h,
        Err(e) => {
            log::error!("magnifier: could not create the magnifier control: {e}");
            return;
        }
    };
    // Never magnify the lens itself (that would make an endless tunnel).
    let mut exclude = [host];
    let _ = MagSetWindowFilterList(mag, MW_FILTERMODE_EXCLUDE, 1, exclude.as_mut_ptr());

    let mut lens = Lens { host, mag, size: (0, 0), shape: (false, -1), zoom: 0.0, on: false };
    THREAD_ID.store(GetCurrentThreadId(), Ordering::SeqCst);
    lens.apply();

    loop {
        let r = GetMessageW(&mut msg, None, 0, 0);
        if r.0 <= 0 {
            break;
        }
        match msg.message {
            WM_APP_APPLY => lens.apply(),
            WM_TIMER if msg.hwnd.0.is_null() && msg.wParam.0 == TIMER_ID => lens.tick(),
            _ => {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
    let _ = DestroyWindow(host);
    let _ = MagUninitialize();
}

pub fn stop() {
    let tid = THREAD_ID.load(Ordering::SeqCst);
    if tid != 0 {
        unsafe {
            let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn colorref_swaps_channels() {
        assert_eq!(super::colorref("#0a84ff"), 0x00FF840A);
        assert_eq!(super::colorref("#fff"), 0x00FFFFFF);
        assert_eq!(super::colorref("#ff0000"), 0x000000FF);
    }
}
