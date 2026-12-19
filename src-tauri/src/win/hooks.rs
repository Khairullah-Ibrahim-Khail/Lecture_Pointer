//! Low-level mouse and keyboard hooks, installed only while a feature needs
//! them (pointer effects need the mouse hook, the keystroke display needs the
//! keyboard hook). The callbacks only post a small message and return at once;
//! they never block or swallow input.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::Sender;
use std::sync::OnceLock;

use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Debug, Clone, Copy)]
pub enum HookMsg {
    /// The mouse moved; the receiver reads the latest position itself.
    Move,
    /// 0 = left, 1 = right, 2 = middle.
    Button { button: u8, down: bool },
    Wheel,
    Key { vk: u32, scan: u32, down: bool },
}

static TX: OnceLock<Sender<HookMsg>> = OnceLock::new();
static THREAD_ID: AtomicU32 = AtomicU32::new(0);
static WANT_MOUSE: AtomicBool = AtomicBool::new(false);
static WANT_KEYS: AtomicBool = AtomicBool::new(false);
/// Set while a Move message is waiting, so a fast mouse sends one message per
/// frame instead of hundreds.
pub static MOVE_PENDING: AtomicBool = AtomicBool::new(false);

const WM_APP_REFRESH: u32 = WM_APP + 1;

fn send(m: HookMsg) {
    if let Some(tx) = TX.get() {
        let _ = tx.send(m);
    }
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        match wparam.0 as u32 {
            WM_MOUSEMOVE => {
                if !MOVE_PENDING.swap(true, Ordering::AcqRel) {
                    send(HookMsg::Move);
                }
            }
            WM_LBUTTONDOWN => send(HookMsg::Button { button: 0, down: true }),
            WM_LBUTTONUP => send(HookMsg::Button { button: 0, down: false }),
            WM_RBUTTONDOWN => send(HookMsg::Button { button: 1, down: true }),
            WM_RBUTTONUP => send(HookMsg::Button { button: 1, down: false }),
            WM_MBUTTONDOWN => send(HookMsg::Button { button: 2, down: true }),
            WM_MBUTTONUP => send(HookMsg::Button { button: 2, down: false }),
            WM_MOUSEWHEEL => send(HookMsg::Wheel),
            _ => {}
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        let down = matches!(wparam.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        let up = matches!(wparam.0 as u32, WM_KEYUP | WM_SYSKEYUP);
        if down || up {
            send(HookMsg::Key { vk: kb.vkCode, scan: kb.scanCode, down });
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

/// Start the hook thread once. Hooks are added and removed later with `want`.
pub fn start(tx: Sender<HookMsg>) {
    if TX.set(tx).is_err() {
        return;
    }
    std::thread::Builder::new()
        .name("input-hooks".into())
        .spawn(|| unsafe { hook_thread() })
        .expect("spawn hook thread");
}

/// Say which hooks are needed now; the hook thread adds or removes them.
pub fn want(mouse: bool, keys: bool) {
    let mouse_changed = WANT_MOUSE.swap(mouse, Ordering::SeqCst) != mouse;
    let keys_changed = WANT_KEYS.swap(keys, Ordering::SeqCst) != keys;
    let changed = mouse_changed || keys_changed;
    let tid = THREAD_ID.load(Ordering::SeqCst);
    if changed && tid != 0 {
        unsafe {
            let _ = PostThreadMessageW(tid, WM_APP_REFRESH, WPARAM(0), LPARAM(0));
        }
    }
}

unsafe fn hook_thread() {
    let mut msg = MSG::default();
    let _ = PeekMessageW(&mut msg, None, WM_USER, WM_USER, PM_NOREMOVE);
    THREAD_ID.store(GetCurrentThreadId(), Ordering::SeqCst);
    let hinst = match GetModuleHandleW(None) {
        Ok(m) => HINSTANCE(m.0),
        Err(e) => {
            log::error!("hooks: GetModuleHandle failed: {e}");
            return;
        }
    };
    let mut mouse: Option<HHOOK> = None;
    let mut keys: Option<HHOOK> = None;
    let refresh = |mouse: &mut Option<HHOOK>, keys: &mut Option<HHOOK>| {
        let wm = WANT_MOUSE.load(Ordering::SeqCst);
        let wk = WANT_KEYS.load(Ordering::SeqCst);
        if wm && mouse.is_none() {
            match SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), Some(hinst), 0) {
                Ok(h) => *mouse = Some(h),
                Err(e) => log::error!("could not install the mouse hook: {e}"),
            }
        } else if !wm {
            if let Some(h) = mouse.take() {
                let _ = UnhookWindowsHookEx(h);
            }
        }
        if wk && keys.is_none() {
            match SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), Some(hinst), 0) {
                Ok(h) => *keys = Some(h),
                Err(e) => log::error!("could not install the keyboard hook: {e}"),
            }
        } else if !wk {
            if let Some(h) = keys.take() {
                let _ = UnhookWindowsHookEx(h);
            }
        }
    };
    refresh(&mut mouse, &mut keys);
    loop {
        let r = GetMessageW(&mut msg, None, 0, 0);
        if r.0 <= 0 {
            break;
        }
        if msg.message == WM_APP_REFRESH {
            refresh(&mut mouse, &mut keys);
            continue;
        }
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    if let Some(h) = mouse {
        let _ = UnhookWindowsHookEx(h);
    }
    if let Some(h) = keys {
        let _ = UnhookWindowsHookEx(h);
    }
}

pub fn stop() {
    let tid = THREAD_ID.load(Ordering::SeqCst);
    if tid != 0 {
        unsafe {
            let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}
