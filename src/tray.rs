//! Notification area icon, messages, and menu.
use crate::{config::Config, copy_wide, wide};
use std::ptr::null;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::{Shell::*, WindowsAndMessaging::*};

pub const WM_TRAY: u32 = WM_APP + 1;
pub const CAPTURE: usize = 1;
pub const RECAPTURE: usize = 2;
pub const SAVE: usize = 3;
pub const SETTINGS: usize = 4;
pub const QUIT: usize = 5;
pub const POINTER: usize = 6;

pub fn icon() -> HICON {
    unsafe {
        let (w, h) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
        LoadImageW(GetModuleHandleW(null()), 1 as _, IMAGE_ICON, w, h, 0) as HICON
    }
}

fn data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut d: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    d.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    d.hWnd = hwnd;
    d.uID = 1;
    d
}

pub fn add(hwnd: HWND, icon: HICON, tip: &str) -> bool {
    let mut d = data(hwnd);
    d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    d.uCallbackMessage = WM_TRAY;
    d.hIcon = icon;
    copy_wide(&mut d.szTip, tip);
    // NIM_ADD fails if the icon is still there: updating it is enough.
    unsafe { Shell_NotifyIconW(NIM_ADD, &d) != 0 || Shell_NotifyIconW(NIM_MODIFY, &d) != 0 }
}

pub fn remove(hwnd: HWND) {
    unsafe { Shell_NotifyIconW(NIM_DELETE, &data(hwnd)) };
}

pub fn tip(hwnd: HWND, text: &str) {
    let mut d = data(hwnd);
    d.uFlags = NIF_TIP;
    copy_wide(&mut d.szTip, text);
    unsafe { Shell_NotifyIconW(NIM_MODIFY, &d) };
}

pub fn notify(hwnd: HWND, title: &str, text: &str, warning: bool) {
    let mut d = data(hwnd);
    d.uFlags = NIF_INFO;
    d.dwInfoFlags = if warning { NIIF_WARNING } else { NIIF_INFO } | NIIF_NOSOUND;
    copy_wide(&mut d.szInfoTitle, title);
    copy_wide(&mut d.szInfo, text);
    unsafe { Shell_NotifyIconW(NIM_MODIFY, &d) };
}

/// Shows the menu and returns the chosen command, or 0 if none.
pub fn menu(hwnd: HWND, c: &Config, can_save: bool) -> usize {
    unsafe {
        let m = CreatePopupMenu();
        let add = |id: usize, text: &str, key: String, flags: u32| {
            let t = if key.is_empty() {
                text.to_string()
            } else {
                format!("{text}\t{key}")
            };
            AppendMenuW(m, MF_STRING | flags, id, wide(&t).as_ptr());
        };
        add(CAPTURE, "&Capture region", c.capture_hotkey.label(), 0);
        add(RECAPTURE, "&Recapture last region", c.recapture_hotkey.label(), 0);
        add(
            SAVE,
            "&Save last capture",
            String::new(),
            if can_save { 0 } else { MF_GRAYED },
        );
        AppendMenuW(m, MF_SEPARATOR, 0, null());
        add(
            POINTER,
            "Include mouse &pointer",
            String::new(),
            if c.show_pointer { MF_CHECKED } else { 0 },
        );
        add(SETTINGS, "Se&ttings…", String::new(), 0);
        add(QUIT, "E&xit", String::new(), 0);
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        // Without foreground status, the menu would not close on an outside click.
        SetForegroundWindow(hwnd);
        let id = TrackPopupMenu(
            m,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            p.x,
            p.y,
            0,
            hwnd,
            null(),
        );
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(m);
        id as usize
    }
}
