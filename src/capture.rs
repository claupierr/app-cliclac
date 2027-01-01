//! Screen reading. All coordinates are physical pixels in virtual-screen
//! space (they can be negative to the left of the primary monitor).
use std::ptr::null_mut;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// 32-bit BGRX image, rows from top to bottom.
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
    /// Rectangle covering both corner pixels, whatever the drag direction.
    pub fn from_corners(a: (i32, i32), b: (i32, i32)) -> Self {
        Region {
            x: a.0.min(b.0),
            y: a.1.min(b.1),
            w: (a.0 - b.0).abs() + 1,
            h: (a.1 - b.1).abs() + 1,
        }
    }

    /// The part shared with `o`, or `None` if they do not overlap.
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
    /// Crops a region, relative to the top-left corner of the image.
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

/// Draws a cursor so that its hot spot is at (`x`, `y`).
unsafe fn draw_cursor(dc: HDC, cursor: HCURSOR, x: i32, y: i32) {
    let mut i: ICONINFO = std::mem::zeroed();
    if GetIconInfo(cursor, &mut i) == 0 {
        return;
    }
    // GetIconInfo returns copies that the caller must free.
    for b in [i.hbmMask, i.hbmColor] {
        if !b.is_null() {
            DeleteObject(b as _);
        }
    }
    let (x, y) = (x - i.xHotspot as i32, y - i.yHotspot as i32);
    DrawIconEx(dc, x, y, cursor, 0, 0, 0, null_mut(), DI_NORMAL);
}

/// Draws the mouse pointer, if it is visible, on a copy of region `r`.
unsafe fn draw_pointer(dc: HDC, r: Region) {
    let mut c: CURSORINFO = std::mem::zeroed();
    c.cbSize = std::mem::size_of::<CURSORINFO>() as u32;
    if GetCursorInfo(&mut c) != 0 && c.flags == CURSOR_SHOWING {
        draw_cursor(dc, c.hCursor, c.ptScreenPos.x - r.x, c.ptScreenPos.y - r.y);
    }
}

/// Reads a region of the screen. Windows leaves the mouse pointer out of it:
/// `pointer` adds it.
pub fn grab(r: Region, pointer: bool) -> Result<Image, String> {
    let r = r.intersect(virtual_screen()).ok_or("The region is off-screen.")?;
    unsafe {
        let screen = GetDC(null_mut());
        if screen.is_null() {
            return Err("The screen is not accessible.".into());
        }
        let dc = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, r.w, r.h);
        let mut out = Err("Could not read the screen.".to_string());
        if !dc.is_null() && !bmp.is_null() {
            let old = SelectObject(dc, bmp as _);
            let copied = BitBlt(dc, 0, 0, r.w, r.h, screen, r.x, r.y, SRCCOPY | CAPTUREBLT);
            if pointer {
                draw_pointer(dc, r);
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_is_drawn_at_its_hot_spot() {
        const SIZE: i32 = 200;
        const AT: (i32, i32) = (50, 60);
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader = header(SIZE, -SIZE);
            let mut bits = null_mut();
            let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            assert!(!bmp.is_null());
            let old = SelectObject(dc, bmp as _);
            let px = std::slice::from_raw_parts_mut(bits as *mut u8, (SIZE * SIZE * 4) as usize);
            px.fill(255);
            draw_cursor(dc, LoadCursorW(null_mut(), IDC_ARROW), AT.0, AT.1);
            GdiFlush();
            let drawn: Vec<(i32, i32)> = px
                .chunks_exact(4)
                .enumerate()
                .filter(|(_, p)| p[..3] != [255; 3])
                .map(|(i, _)| (i as i32 % SIZE, i as i32 / SIZE))
                .collect();
            SelectObject(dc, old);
            DeleteObject(bmp as _);
            DeleteDC(dc);
            // The tip of the arrow is its hot spot: everything else is below and to the right.
            let left = drawn.iter().map(|p| p.0).min().expect("the cursor is drawn");
            let top = drawn.iter().map(|p| p.1).min().unwrap();
            assert!((0..4).contains(&(left - AT.0)), "left edge: {left}");
            assert!((0..4).contains(&(top - AT.1)), "top edge: {top}");
        }
    }
}
