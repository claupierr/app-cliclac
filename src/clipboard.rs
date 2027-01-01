//! Puts a capture on the clipboard.
use crate::{
    capture::{header, Image},
    encode::Format,
    wide,
};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use windows_sys::Win32::Foundation::{GlobalFree, HWND};
use windows_sys::Win32::System::{DataExchange::*, Memory::*};

pub const CF_DIB: u32 = 8;
pub const CF_HDROP: u32 = 15;

pub fn register(name: &str) -> u32 {
    unsafe { RegisterClipboardFormatW(wide(name).as_ptr()) }
}

/// Uncompressed bitmap, for applications that read nothing else.
pub fn dib(img: &Image) -> Vec<u8> {
    let h = header(img.width as i32, img.height as i32);
    let mut v = Vec::with_capacity(40 + img.bgrx.len());
    v.extend_from_slice(unsafe { std::slice::from_raw_parts(&h as *const _ as *const u8, 40) });
    for row in img.bgrx.chunks_exact(img.width as usize * 4).rev() {
        v.extend_from_slice(row);
    }
    v
}

/// DROPFILES structure followed by a single path.
pub fn hdrop(path: &Path) -> Vec<u8> {
    use std::os::windows::ffi::OsStrExt;
    let mut v = Vec::new();
    for n in [20u32, 0, 0, 0, 1] {
        v.extend_from_slice(&n.to_le_bytes());
    }
    for u in path.as_os_str().encode_wide().chain([0, 0]) {
        v.extend_from_slice(&u.to_le_bytes());
    }
    v
}

struct Open;
impl Drop for Open {
    fn drop(&mut self) {
        unsafe { CloseClipboard() };
    }
}

/// Replaces the clipboard contents; the order of the formats is kept.
pub fn set(owner: HWND, items: &[(u32, Vec<u8>)]) -> Result<(), String> {
    unsafe {
        // Another application may hold it open for a moment.
        let mut tries = 0;
        while OpenClipboard(owner) == 0 {
            tries += 1;
            if tries == 20 {
                return Err("The clipboard is in use by another application.".into());
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        let _close = Open;
        if EmptyClipboard() == 0 {
            return Err("Could not empty the clipboard.".into());
        }
        for (fmt, data) in items {
            let h = GlobalAlloc(GMEM_MOVEABLE, data.len());
            let p = if h.is_null() { h } else { GlobalLock(h) };
            if p.is_null() {
                if !h.is_null() {
                    GlobalFree(h);
                }
                return Err("Not enough memory.".into());
            }
            std::ptr::copy_nonoverlapping(data.as_ptr(), p as *mut u8, data.len());
            GlobalUnlock(h);
            if SetClipboardData(*fmt, h).is_null() {
                GlobalFree(h);
                return Err("Windows did not accept the image on the clipboard.".into());
            }
        }
        Ok(())
    }
}

/// Cliclac's own temporary folder. It is used to paste WebP, which
/// applications can only read as a file.
fn temp_dir() -> PathBuf {
    std::env::temp_dir().join("Cliclac")
}

/// Deletes the temporary WebP files (and nothing else).
pub fn clean_temp() {
    for f in std::fs::read_dir(temp_dir()).into_iter().flatten().flatten() {
        if f.path().extension().is_some_and(|e| e == "webp") {
            let _ = std::fs::remove_file(f.path());
        }
    }
    let _ = std::fs::remove_dir(temp_dir()); // fails if the folder is not empty
}

/// Puts the capture on the clipboard: compressed format first, bitmap as a fallback.
/// Checked with PowerPoint 365: JFIF and PNG are kept byte for byte.
pub fn put(owner: HWND, img: &Image, data: &[u8], f: Format, name: &str) -> Result<(), String> {
    let mut items = match f {
        Format::Jpg { .. } => vec![(register("JFIF"), data.to_vec())],
        Format::Png { .. } => vec![(register("PNG"), data.to_vec())],
        Format::Webp { .. } => {
            let mut v = vec![(register("image/webp"), data.to_vec())];
            // One file per capture: an application may read its own later on.
            // Without a file, the other formats are still usable.
            let _ = std::fs::create_dir_all(temp_dir());
            if let Ok(file) = crate::naming::save(&temp_dir(), name, data) {
                v.push((CF_HDROP, hdrop(&file)));
            }
            v
        }
    };
    items.push((CF_DIB, dib(img)));
    set(owner, &items)
}
