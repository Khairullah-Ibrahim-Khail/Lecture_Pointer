//! Screen capture (GDI), PNG encoding and the image clipboard.

use std::path::PathBuf;

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::CF_DIB;

pub struct Rgba {
    pub width: u32,
    pub height: u32,
    /// Top-down BGRA rows.
    pub bgra: Vec<u8>,
}

/// Copy a rectangle of the screen (physical pixels).
pub fn capture_rect(x: i32, y: i32, w: i32, h: i32) -> Result<Rgba, String> {
    if w <= 0 || h <= 0 {
        return Err("Nothing to capture".into());
    }
    unsafe {
        let screen = GetDC(None);
        if screen.0.is_null() {
            return Err("Could not access the screen".into());
        }
        let mem = CreateCompatibleDC(Some(screen));
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(mem, bmp.into());
        let ok = BitBlt(mem, 0, 0, w, h, Some(screen), x, y, SRCCOPY | CAPTUREBLT).is_ok();
        SelectObject(mem, old);
        let result = if ok { bitmap_pixels(mem, bmp, w, h) } else { Err("Screen copy failed".into()) };
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        result
    }
}

unsafe fn bitmap_pixels(dc: HDC, bmp: HBITMAP, w: i32, h: i32) -> Result<Rgba, String> {
    let mut bi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut buf = vec![0u8; (w * h * 4) as usize];
    let lines = GetDIBits(dc, bmp, 0, h as u32, Some(buf.as_mut_ptr() as *mut _), &mut bi, DIB_RGB_COLORS);
    if lines == 0 {
        return Err("Could not read the captured pixels".into());
    }
    Ok(Rgba { width: w as u32, height: h as u32, bgra: buf })
}

/// Screen pictures are always opaque, so write plain RGB (smaller and faster).
pub fn encode_png(img: &Rgba) -> Result<Vec<u8>, String> {
    let mut rgb = Vec::with_capacity(img.bgra.len() / 4 * 3);
    for px in img.bgra.chunks_exact(4) {
        rgb.extend_from_slice(&[px[2], px[1], px[0]]);
    }
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, img.width, img.height);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        let mut writer = enc.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(&rgb).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

pub fn default_screenshot_dir() -> PathBuf {
    let base = std::env::var("USERPROFILE").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("."));
    base.join("Pictures").join("Lecture Pointer")
}

/// Save as PNG into `folder` (or Pictures\Lecture Pointer) and return the path.
pub fn save_png(img: &Rgba, folder: &str) -> Result<PathBuf, String> {
    let dir = if folder.trim().is_empty() { default_screenshot_dir() } else { PathBuf::from(folder.trim()) };
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    let stamp = chrono::Local::now().format("%Y-%m-%d %H.%M.%S");
    let mut path = dir.join(format!("Lecture {stamp}.png"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("Lecture {stamp} ({n}).png"));
        n += 1;
    }
    let bytes = encode_png(img)?;
    std::fs::write(&path, bytes).map_err(|e| format!("Could not save the picture: {e}"))?;
    Ok(path)
}

/// Put an image on the clipboard as CF_DIB (understood by every Windows app).
pub fn copy_image(img: &Rgba) -> Result<(), String> {
    let header = BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: img.width as i32,
        biHeight: img.height as i32, // bottom-up for the clipboard
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        biSizeImage: img.width * img.height * 4,
        ..Default::default()
    };
    let hsize = std::mem::size_of::<BITMAPINFOHEADER>();
    let total = hsize + img.bgra.len();
    unsafe {
        let mem = GlobalAlloc(GMEM_MOVEABLE, total).map_err(|e| e.to_string())?;
        let ptr = GlobalLock(mem) as *mut u8;
        if ptr.is_null() {
            let _ = GlobalFree(Some(mem));
            return Err("Out of memory".into());
        }
        std::ptr::copy_nonoverlapping(&header as *const _ as *const u8, ptr, hsize);
        let row = (img.width * 4) as usize;
        for y in 0..img.height as usize {
            let src = &img.bgra[y * row..(y + 1) * row];
            let dst_row = img.height as usize - 1 - y;
            let dst = ptr.add(hsize + dst_row * row);
            std::ptr::copy_nonoverlapping(src.as_ptr(), dst, row);
            // Force opaque alpha: some apps treat 0 alpha as transparent.
            for x in 0..img.width as usize {
                *dst.add(x * 4 + 3) = 255;
            }
        }
        let _ = GlobalUnlock(mem);
        let mut opened = false;
        for _ in 0..10 {
            if OpenClipboard(None).is_ok() {
                opened = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        if !opened {
            let _ = GlobalFree(Some(mem));
            return Err("The clipboard is busy".into());
        }
        let _ = EmptyClipboard();
        let r = SetClipboardData(CF_DIB.0 as u32, Some(HANDLE(mem.0)));
        let _ = CloseClipboard();
        match r {
            Ok(_) => Ok(()),
            Err(e) => {
                let _ = GlobalFree(Some(mem));
                Err(format!("Could not copy the image: {e}"))
            }
        }
    }
}
