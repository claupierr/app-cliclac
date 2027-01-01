//! Sélection d'une zone à la souris sur une image figée de l'écran.
use crate::{capture::*, wide};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::{HiDpi::GetDpiForSystem, Input::KeyboardAndMouse::*, WindowsAndMessaging::*};

/// Contexte mémoire et son bitmap, libérés ensemble.
struct Layer {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
}

impl Layer {
    fn new(w: i32, h: i32, pixels: Option<&[u8]>) -> Option<Layer> {
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader = header(w, -h);
            let mut bits = null_mut();
            let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bmp.is_null() {
                DeleteDC(dc);
                return None;
            }
            if let Some(p) = pixels {
                assert_eq!(p.len(), w as usize * h as usize * 4);
                std::ptr::copy_nonoverlapping(p.as_ptr(), bits as *mut u8, p.len());
            }
            Some(Layer {
                dc,
                bmp,
                old: SelectObject(dc, bmp as _),
            })
        }
    }
}

impl Drop for Layer {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp as _);
            DeleteDC(self.dc);
        }
    }
}

struct State {
    w: i32,
    h: i32,
    bright: Layer,
    dim: Layer,
    back: Layer,
    font: HFONT,
    dpi: i32,
    start: Option<(i32, i32)>,
    cur: (i32, i32),
    done: bool,
    result: Option<Region>,
}

impl State {
    fn selection(&self) -> Option<Region> {
        self.start.map(|s| Region::from_corners(s, self.cur))
    }

    /// Zone à redessiner pour une sélection : cadre et étiquette compris.
    fn dirty(&self) -> Option<RECT> {
        let m = 40 * self.dpi / 96;
        self.selection().map(|r| RECT {
            left: r.x - m,
            top: r.y - m,
            right: r.x + r.w + 4 * m,
            bottom: r.y + r.h + m,
        })
    }
}

/// Affiche `frozen` en plein écran virtuel et attend un tracé. Le résultat est
/// relatif au coin haut gauche de l'image ; `None` si l'utilisateur annule.
pub fn select(frozen: &Image, screen: Region) -> Result<Option<Region>, String> {
    let (w, h) = (frozen.width as i32, frozen.height as i32);
    let dark: Vec<u8> = frozen.bgrx.iter().map(|&b| (b as u16 * 140 / 255) as u8).collect();
    let layers = (
        Layer::new(w, h, Some(&frozen.bgrx)),
        Layer::new(w, h, Some(&dark)),
        Layer::new(w, h, None),
    );
    drop(dark);
    let (Some(bright), Some(dim), Some(back)) = layers else {
        return Err("Mémoire graphique insuffisante.".into());
    };
    unsafe {
        let dpi = GetDpiForSystem() as i32;
        let font = CreateFontW(
            -13 * dpi / 96,
            0,
            0,
            0,
            FW_SEMIBOLD as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            CLEARTYPE_QUALITY as u32,
            0,
            wide("Segoe UI").as_ptr(),
        );
        let state = Box::into_raw(Box::new(State {
            w,
            h,
            bright,
            dim,
            back,
            font,
            dpi,
            start: None,
            cur: (0, 0),
            done: false,
            result: None,
        }));
        let inst = GetModuleHandleW(null());
        let class = wide("CliclacOverlay");
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: inst,
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), IDC_CROSS),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class.as_ptr(),
        };
        RegisterClassW(&wc); // échoue sans conséquence si la classe existe déjà
        let previous = GetForegroundWindow();
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class.as_ptr(),
            wide("Cliclac").as_ptr(),
            WS_POPUP,
            screen.x,
            screen.y,
            w,
            h,
            null_mut(),
            null_mut(),
            inst,
            null(),
        );
        if !hwnd.is_null() {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, state as isize);
            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
            SetFocus(hwnd);
            let mut m: MSG = std::mem::zeroed();
            // `done` est modifié par la procédure de fenêtre, via ce même pointeur.
            #[allow(clippy::while_immutable_condition)]
            while !(*state).done {
                if GetMessageW(&mut m, null_mut(), 0, 0) <= 0 {
                    PostQuitMessage(m.wParam as i32);
                    break;
                }
                DispatchMessageW(&m);
            }
            (*state).done = true;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            DestroyWindow(hwnd);
            // Rend la main à l'application d'origine, prête pour Ctrl+V. Depuis le
            // menu, c'était notre fenêtre invisible : Windows choisit la suivante.
            if IsWindowVisible(previous) != 0 {
                SetForegroundWindow(previous);
            }
        }
        let state = Box::from_raw(state);
        DeleteObject(state.font as _);
        if hwnd.is_null() {
            Err("L'écran de sélection n'a pas pu s'ouvrir.".into())
        } else {
            Ok(state.result)
        }
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let s = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut State;
    if s.is_null() {
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    // Aucune référence longue : certains appels Win32 rappellent cette fonction.
    let (w, h) = ((*s).w, (*s).h);
    let point = || {
        (
            (lp as i16 as i32).clamp(0, w - 1),
            ((lp >> 16) as i16 as i32).clamp(0, h - 1),
        )
    };
    match msg {
        WM_LBUTTONDOWN => {
            (*s).start = Some(point());
            (*s).cur = point();
            SetCapture(hwnd);
        }
        WM_MOUSEMOVE => {
            if (*s).start.is_some() {
                let before = (*s).dirty();
                (*s).cur = point();
                for r in [before, (*s).dirty()].into_iter().flatten() {
                    InvalidateRect(hwnd, &r, 0);
                }
            }
        }
        WM_LBUTTONUP => {
            if (*s).start.is_some() {
                (*s).cur = point();
                let r = (*s).selection();
                (*s).start = None;
                ReleaseCapture();
                // Un simple clic n'est pas un tracé : on attend le suivant.
                if r.is_some_and(|r| r.w > 2 && r.h > 2) {
                    (*s).result = r;
                    (*s).done = true;
                } else {
                    InvalidateRect(hwnd, null(), 0);
                }
            }
        }
        WM_RBUTTONUP | WM_CLOSE => (*s).done = true,
        WM_KEYDOWN if wp == VK_ESCAPE as usize => (*s).done = true,
        WM_ACTIVATE if wp & 0xFFFF == WA_INACTIVE as usize => (*s).done = true,
        WM_ERASEBKGND => return 1,
        WM_PAINT => paint(hwnd, &*s),
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}

unsafe fn paint(hwnd: HWND, s: &State) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let dc = BeginPaint(hwnd, &mut ps);
    let p = ps.rcPaint;
    let (pw, ph) = (p.right - p.left, p.bottom - p.top);
    let b = s.back.dc;
    BitBlt(b, p.left, p.top, pw, ph, s.dim.dc, p.left, p.top, SRCCOPY);
    if let Some(r) = s.selection() {
        BitBlt(b, r.x, r.y, r.w, r.h, s.bright.dc, r.x, r.y, SRCCOPY);
        let t = (s.dpi / 96).max(1);
        let blue = CreateSolidBrush(0x00F5A542);
        for (x, y, w, h) in [
            (r.x - t, r.y - t, r.w + 2 * t, t),
            (r.x - t, r.y + r.h, r.w + 2 * t, t),
            (r.x - t, r.y, t, r.h),
            (r.x + r.w, r.y, t, r.h),
        ] {
            FillRect(
                b,
                &RECT {
                    left: x,
                    top: y,
                    right: x + w,
                    bottom: y + h,
                },
                blue,
            );
        }
        DeleteObject(blue as _);

        let text = wide(&format!("{} × {}", r.w, r.h));
        let n = text.len() as i32 - 1;
        let old = SelectObject(b, s.font as _);
        let mut size = SIZE { cx: 0, cy: 0 };
        GetTextExtentPoint32W(b, text.as_ptr(), n, &mut size);
        let pad = 5 * s.dpi / 96;
        let (lw, lh) = (size.cx + 2 * pad, size.cy + pad);
        // Au-dessus de la zone, ou à l'intérieur s'il n'y a pas la place.
        let x = r.x.min(s.w - lw).max(0);
        let y = if r.y >= lh + pad { r.y - lh - pad } else { r.y + pad };
        let bg = CreateSolidBrush(0x00202020);
        FillRect(
            b,
            &RECT {
                left: x,
                top: y,
                right: x + lw,
                bottom: y + lh,
            },
            bg,
        );
        DeleteObject(bg as _);
        SetBkMode(b, TRANSPARENT as i32);
        SetTextColor(b, 0x00FFFFFF);
        TextOutW(b, x + pad, y + pad / 2, text.as_ptr(), n);
        SelectObject(b, old);
    }
    BitBlt(dc, p.left, p.top, pw, ph, b, p.left, p.top, SRCCOPY);
    EndPaint(hwnd, &ps);
}
