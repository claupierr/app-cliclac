//! Lecture de l'écran. Toutes les coordonnées sont en pixels physiques, dans
//! l'espace de l'écran virtuel (négatives possibles à gauche du principal).
use std::ptr::null_mut;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Image 32 bits BGRX, lignes de haut en bas.
#[derive(Clone)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub bgrx: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Region {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Region {
    /// Rectangle couvrant deux pixels inclus, quel que soit le sens du tracé.
    pub fn from_corners(a: (i32, i32), b: (i32, i32)) -> Self {
        Region {
            x: a.0.min(b.0),
            y: a.1.min(b.1),
            w: (a.0 - b.0).abs() + 1,
            h: (a.1 - b.1).abs() + 1,
        }
    }

    /// Partie commune avec `o`, ou `None` si elles ne se touchent pas.
    pub fn intersect(self, o: Region) -> Option<Region> {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        let r = self.x.saturating_add(self.w).min(o.x.saturating_add(o.w));
        let b = self.y.saturating_add(self.h).min(o.y.saturating_add(o.h));
        (r > x && b > y).then(|| Region {
            x,
            y,
            w: r - x,
            h: b - y,
        })
    }
}

impl Image {
    /// Découpe une zone, exprimée par rapport au coin haut gauche de l'image.
    pub fn crop(&self, r: Region) -> Option<Image> {
        let r = r.intersect(Region {
            x: 0,
            y: 0,
            w: self.width as i32,
            h: self.height as i32,
        })?;
        let (x, y, w, h) = (r.x as usize, r.y as usize, r.w as usize, r.h as usize);
        let bgrx = self
            .bgrx
            .chunks_exact(self.width as usize * 4)
            .skip(y)
            .take(h)
            .flat_map(|row| &row[x * 4..(x + w) * 4])
            .copied()
            .collect();
        Some(Image {
            width: r.w as u32,
            height: r.h as u32,
            bgrx,
        })
    }
}

pub fn virtual_screen() -> Region {
    unsafe {
        Region {
            x: GetSystemMetrics(SM_XVIRTUALSCREEN),
            y: GetSystemMetrics(SM_YVIRTUALSCREEN),
            w: GetSystemMetrics(SM_CXVIRTUALSCREEN),
            h: GetSystemMetrics(SM_CYVIRTUALSCREEN),
        }
    }
}

pub fn grab(r: Region) -> Result<Image, String> {
    let r = r.intersect(virtual_screen()).ok_or("La zone est hors de l'écran.")?;
    unsafe {
        let screen = GetDC(null_mut());
        if screen.is_null() {
            return Err("Écran inaccessible.".into());
        }
        let dc = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, r.w, r.h);
        let mut out = Err("La lecture de l'écran a échoué.".to_string());
        if !dc.is_null() && !bmp.is_null() {
            let old = SelectObject(dc, bmp as _);
            let copied = BitBlt(dc, 0, 0, r.w, r.h, screen, r.x, r.y, SRCCOPY | CAPTUREBLT);
            SelectObject(dc, old);
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader = header(r.w, -r.h);
            let mut px = vec![0u8; r.w as usize * r.h as usize * 4];
            let lines = GetDIBits(dc, bmp, 0, r.h as u32, px.as_mut_ptr() as _, &mut bi, DIB_RGB_COLORS);
            if copied != 0 && lines == r.h {
                out = Ok(Image {
                    width: r.w as u32,
                    height: r.h as u32,
                    bgrx: px,
                });
            }
        }
        if !bmp.is_null() {
            DeleteObject(bmp as _);
        }
        if !dc.is_null() {
            DeleteDC(dc);
        }
        ReleaseDC(null_mut(), screen);
        out
    }
}

pub fn header(w: i32, h: i32) -> BITMAPINFOHEADER {
    BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: w,
        biHeight: h,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB,
        biSizeImage: (w.unsigned_abs() * h.unsigned_abs()) * 4,
        biXPelsPerMeter: 3780,
        biYPelsPerMeter: 3780,
        biClrUsed: 0,
        biClrImportant: 0,
    }
}
