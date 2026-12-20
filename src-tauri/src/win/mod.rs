//! Windows-only helpers. Every function takes window handles as `isize`
//! so callers never depend on a particular `windows` crate version.

pub mod capture;
pub mod fx;
pub mod hooks;
pub mod magnifier;

use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn hwnd(h: isize) -> HWND {
    HWND(h as *mut core::ffi::c_void)
}

pub fn cursor_pos() -> (i32, i32) {
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    (p.x, p.y)
}

pub fn foreground() -> isize {
    unsafe { GetForegroundWindow().0 as isize }
}

pub fn is_window(h: isize) -> bool {
    h != 0 && unsafe { IsWindow(Some(hwnd(h))).as_bool() }
}

/// Give focus back to the app the teacher was using (e.g. PowerPoint).
pub fn restore_foreground(h: isize) {
    if !is_window(h) {
        return;
    }
    unsafe {
        if IsIconic(hwnd(h)).as_bool() {
            return;
        }
        let _ = SetForegroundWindow(hwnd(h));
    }
}

/// Bring one of our windows to the front with keyboard focus. Used only when
/// the teacher asked for it (a shortcut or a toolbar click).
pub fn force_foreground(h: isize) {
    unsafe {
        let target = hwnd(h);
        let fg = GetForegroundWindow();
        if fg == target {
            return;
        }
        let me = GetCurrentThreadId();
        let fg_thread = if fg.0.is_null() { 0 } else { GetWindowThreadProcessId(fg, None) };
        let attached = fg_thread != 0 && fg_thread != me && AttachThreadInput(me, fg_thread, true).as_bool();
        let _ = BringWindowToTop(target);
        let _ = SetForegroundWindow(target);
        if attached {
            let _ = AttachThreadInput(me, fg_thread, false);
        }
    }
}

/// Put a window at the top of the always-on-top band without activating it.
pub fn raise_topmost(h: isize) {
    unsafe {
        let _ = SetWindowPos(hwnd(h), Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

/// Minimize to the taskbar without moving focus to some other window.
pub fn minimize_quietly(h: isize) {
    unsafe {
        let _ = ShowWindow(hwnd(h), SW_SHOWMINNOACTIVE);
    }
}

/// Bring a minimized window back without taking focus from the app in front.
pub fn restore_quietly(h: isize) {
    unsafe {
        let _ = ShowWindow(hwnd(h), SW_SHOWNOACTIVATE);
    }
}

pub fn is_minimized(h: isize) -> bool {
    is_window(h) && unsafe { IsIconic(hwnd(h)).as_bool() }
}

/// The character a key produces in the keyboard layout of the app in front,
/// without disturbing that app's dead-key state.
pub fn key_char(vk: u32, scan: u32, shift: bool) -> Option<String> {
    unsafe {
        let fg = GetForegroundWindow();
        let tid = if fg.0.is_null() { 0 } else { GetWindowThreadProcessId(fg, None) };
        let hkl = GetKeyboardLayout(tid);
        let mut state = [0u8; 256];
        if shift {
            state[VK_SHIFT.0 as usize] = 0x80;
        }
        if GetKeyState(VK_CAPITAL.0 as i32) & 1 != 0 {
            state[VK_CAPITAL.0 as usize] = 0x01;
        }
        let mut buf = [0u16; 8];
        // Flag 0x4: do not change the keyboard state (Windows 10 1607+).
        let n = ToUnicodeEx(vk, scan, &state, &mut buf, 0x4, Some(hkl));
        if n <= 0 {
            return None;
        }
        let s = String::from_utf16_lossy(&buf[..n as usize]);
        if s.chars().any(|c| c.is_control()) {
            return None;
        }
        Some(s)
    }
}

pub fn open_path(path: &str) -> Result<(), String> {
    use windows::core::HSTRING;
    use windows::Win32::UI::Shell::ShellExecuteW;
    let r = unsafe { ShellExecuteW(None, &HSTRING::from("open"), &HSTRING::from(path), None, None, SW_SHOWNORMAL) };
    if r.0 as isize > 32 {
        Ok(())
    } else {
        Err(format!("Could not open {path}"))
    }
}
