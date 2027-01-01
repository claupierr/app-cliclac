//! Dépôt d'une capture dans le presse-papiers.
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

/// Bitmap non compressé, pour les applications qui ne lisent que cela.
pub fn dib(img: &Image) -> Vec<u8> {
    let h = header(img.width as i32, img.height as i32);
    let mut v = Vec::with_capacity(40 + img.bgrx.len());
    v.extend_from_slice(unsafe { std::slice::from_raw_parts(&h as *const _ as *const u8, 40) });
    for row in img.bgrx.chunks_exact(img.width as usize * 4).rev() {
        v.extend_from_slice(row);
    }
    v
}

/// Structure DROPFILES suivie d'un seul chemin.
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

/// Remplace le contenu du presse-papiers ; l'ordre des formats est conservé.
pub fn set(owner: HWND, items: &[(u32, Vec<u8>)]) -> Result<(), String> {
    unsafe {
        // Une autre application peut le tenir ouvert un court instant.
        let mut tries = 0;
        while OpenClipboard(owner) == 0 {
            tries += 1;
            if tries == 20 {
                return Err("Le presse-papiers est occupé par une autre application.".into());
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        let _close = Open;
        if EmptyClipboard() == 0 {
            return Err("Le presse-papiers n'a pas pu être vidé.".into());
        }
        for (fmt, data) in items {
            let h = GlobalAlloc(GMEM_MOVEABLE, data.len());
            let p = if h.is_null() { h } else { GlobalLock(h) };
            if p.is_null() {
                if !h.is_null() {
                    GlobalFree(h);
                }
                return Err("Mémoire insuffisante.".into());
            }
            std::ptr::copy_nonoverlapping(data.as_ptr(), p as *mut u8, data.len());
            GlobalUnlock(h);
            if SetClipboardData(*fmt, h).is_null() {
                GlobalFree(h);
                return Err("Windows a refusé l'image dans le presse-papiers.".into());
            }
        }
        Ok(())
    }
}

/// Dossier temporaire propre à Cliclac. Il sert au collage du WebP, que les
/// applications ne savent lire que sous forme de fichier.
fn temp_dir() -> PathBuf {
    std::env::temp_dir().join("Cliclac")
}

/// Supprime les WebP temporaires (rien d'autre).
pub fn clean_temp() {
    for f in std::fs::read_dir(temp_dir()).into_iter().flatten().flatten() {
        if f.path().extension().is_some_and(|e| e == "webp") {
            let _ = std::fs::remove_file(f.path());
        }
    }
    let _ = std::fs::remove_dir(temp_dir()); // échoue s'il n'est pas vide
}

/// Dépose la capture : format compressé d'abord, bitmap en secours.
/// Vérifié avec PowerPoint 365 : JFIF et PNG y sont conservés à l'octet près.
pub fn put(owner: HWND, img: &Image, data: &[u8], f: Format, name: &str) -> Result<(), String> {
    let mut items = match f {
        Format::Jpg { .. } => vec![(register("JFIF"), data.to_vec())],
        Format::Png { .. } => vec![(register("PNG"), data.to_vec())],
        Format::Webp { .. } => {
            let mut v = vec![(register("image/webp"), data.to_vec())];
            // Un fichier par capture : une application peut lire le sien plus
            // tard. Sans fichier, les autres formats restent utilisables.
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
