//! One small surface over the operating system. Windows has the full
//! implementation; on other systems these are safe no-ops or clear errors
//! (see docs/PLATFORM-SUPPORT.md).

pub use imp::*;

#[derive(Debug, Clone, Copy)]
pub enum InputMsg {
    Move,
    Button { button: u8, down: bool },
    Key { vk: u32, scan: u32, down: bool },
}

pub struct Image {
    #[cfg_attr(not(windows), allow(dead_code))]
    pub(crate) inner: ImageInner,
}

#[cfg(windows)]
mod imp {
    use super::{Image, InputMsg};
    use crate::effects::FxConfig;
    use crate::settings::{Magnifier, Settings};
    use crate::win;
    use std::sync::mpsc::Sender;

    pub type ImageInner = win::capture::Rgba;

    pub fn cursor_pos() -> (i32, i32) {
        win::cursor_pos()
    }
    pub fn foreground() -> isize {
        win::foreground()
    }
    pub fn restore_foreground(h: isize) {
        win::restore_foreground(h)
    }
    pub fn force_foreground(h: isize) {
        win::force_foreground(h)
    }
    pub fn raise_topmost(h: isize) {
        win::raise_topmost(h)
    }
    pub fn minimize_quietly(h: isize) {
        win::minimize_quietly(h)
    }
    pub fn restore_quietly(h: isize) {
        win::restore_quietly(h)
    }
    pub fn is_minimized(h: isize) -> bool {
        win::is_minimized(h)
    }
    pub fn key_char(vk: u32, scan: u32, shift: bool) -> Option<String> {
        win::key_char(vk, scan, shift)
    }
    pub fn open_path(p: &str) -> Result<(), String> {
        win::open_path(p)
    }

    /// Start the input hooks; messages are forwarded to `tx`.
    pub fn start_input(tx: Sender<InputMsg>) {
        let (htx, hrx) = std::sync::mpsc::channel::<win::hooks::HookMsg>();
        win::hooks::start(htx);
        std::thread::Builder::new()
            .name("input-forward".into())
            .spawn(move || {
                for m in hrx {
                    let out = match m {
                        win::hooks::HookMsg::Move => InputMsg::Move,
                        win::hooks::HookMsg::Button { button, down } => InputMsg::Button { button, down },
                        win::hooks::HookMsg::Key { vk, scan, down } => InputMsg::Key { vk, scan, down },
                        win::hooks::HookMsg::Wheel => continue,
                    };
                    if tx.send(out).is_err() {
                        break;
                    }
                }
            })
            .expect("spawn input forwarder");
    }
    pub fn input_wanted(mouse: bool, keys: bool) {
        win::hooks::want(mouse, keys)
    }
    pub fn move_handled() {
        win::hooks::MOVE_PENDING.store(false, std::sync::atomic::Ordering::Release);
    }

    pub fn lens(m: &Magnifier, enabled: bool) {
        win::magnifier::apply(win::magnifier::LensConfig {
            enabled,
            zoom: m.zoom as f32,
            width: m.width as f32,
            height: m.height as f32,
            round: m.round,
            border_color: win::magnifier::colorref(&m.border_color),
            border: m.border_width as f32,
        });
    }

    /// Show the pointer effects (highlight, click rings, spotlight, crosshair, trail).
    pub fn fx_apply(s: &Settings) {
        win::fx::apply(FxConfig::from_settings(s))
    }
    pub fn fx_wake() {
        win::fx::wake()
    }
    pub fn fx_click(x: i32, y: i32, button: u8) {
        win::fx::click(x, y, button)
    }
    pub fn fx_hide(hidden: bool) {
        win::fx::set_hidden(hidden)
    }
    pub fn fx_raise() {
        win::fx::raise()
    }

    pub fn capture(x: i32, y: i32, w: i32, h: i32) -> Result<Image, String> {
        let img = win::capture::capture_rect(x, y, w, h)?;
        Ok(Image { inner: img })
    }
    pub fn encode_png(img: &Image) -> Result<Vec<u8>, String> {
        win::capture::encode_png(&img.inner)
    }
    pub fn save_png(img: &Image, folder: &str) -> Result<std::path::PathBuf, String> {
        win::capture::save_png(&img.inner, folder)
    }
    pub fn copy_image(img: &Image) -> Result<(), String> {
        win::capture::copy_image(&img.inner)
    }
    pub fn default_save_dir() -> std::path::PathBuf {
        win::capture::default_screenshot_dir()
    }

    pub fn shutdown() {
        win::hooks::stop();
        win::magnifier::stop();
        win::fx::stop();
    }
}

#[cfg(not(windows))]
mod imp {
    use super::{Image, InputMsg};
    use crate::settings::{Magnifier, Settings};
    use std::sync::mpsc::Sender;

    pub struct ImageInner;

    const UNSUPPORTED: &str = "This feature is available on Windows only in this version.";

    pub fn cursor_pos() -> (i32, i32) {
        (0, 0)
    }
    pub fn foreground() -> isize {
        0
    }
    pub fn restore_foreground(_h: isize) {}
    pub fn force_foreground(_h: isize) {}
    pub fn raise_topmost(_h: isize) {}
    pub fn minimize_quietly(_h: isize) {}
    pub fn restore_quietly(_h: isize) {}
    pub fn is_minimized(_h: isize) -> bool {
        false
    }
    pub fn key_char(_vk: u32, _scan: u32, _shift: bool) -> Option<String> {
        None
    }
    pub fn open_path(p: &str) -> Result<(), String> {
        let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
        std::process::Command::new(opener).arg(p).spawn().map(|_| ()).map_err(|e| e.to_string())
    }
    pub fn start_input(_tx: Sender<InputMsg>) {}
    pub fn input_wanted(_mouse: bool, _keys: bool) {}
    pub fn move_handled() {}
    pub fn lens(_m: &Magnifier, _enabled: bool) {}
    pub fn fx_apply(_s: &Settings) {}
    pub fn fx_wake() {}
    pub fn fx_click(_x: i32, _y: i32, _button: u8) {}
    pub fn fx_hide(_hidden: bool) {}
    pub fn fx_raise() {}
    pub fn capture(_x: i32, _y: i32, _w: i32, _h: i32) -> Result<Image, String> {
        Err(UNSUPPORTED.into())
    }
    pub fn encode_png(_img: &Image) -> Result<Vec<u8>, String> {
        Err(UNSUPPORTED.into())
    }
    pub fn save_png(_img: &Image, _folder: &str) -> Result<std::path::PathBuf, String> {
        Err(UNSUPPORTED.into())
    }
    pub fn copy_image(_img: &Image) -> Result<(), String> {
        Err(UNSUPPORTED.into())
    }
    pub fn default_save_dir() -> std::path::PathBuf {
        std::path::PathBuf::from(".")
    }
    pub fn shutdown() {}
}
