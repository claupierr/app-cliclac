//! Icône de la zone de notification, messages et menu.
use crate::{config::Config, copy_wide, wide};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::{Controls::*, Shell::*, WindowsAndMessaging::*};

pub const WM_TRAY: u32 = WM_APP + 1;
pub const CAPTURE: usize = 1;
pub const RECAPTURE: usize = 2;
pub const SAVE: usize = 3;
pub const SETTINGS: usize = 4;
pub const QUIT: usize = 5;

pub fn icon() -> HICON {
    unsafe {
        let mut h = null_mut();
        LoadIconMetric(GetModuleHandleW(null()), 1 as _, LIM_SMALL, &mut h);
        h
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
    // NIM_ADD échoue si l'icône est encore là : il suffit de la mettre à jour.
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

/// Affiche le menu et renvoie la commande choisie, 0 si aucune.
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
        add(CAPTURE, "&Capturer une zone", c.touche_capture.label(), 0);
        add(
            RECAPTURE,
            "&Re-capturer la dernière zone",
            c.touche_recapture.label(),
            0,
        );
        add(
            SAVE,
            "&Enregistrer la dernière capture",
            String::new(),
            if can_save { 0 } else { MF_GRAYED },
        );
        AppendMenuW(m, MF_SEPARATOR, 0, null());
        add(SETTINGS, "&Paramètres…", String::new(), 0);
        add(QUIT, "&Quitter", String::new(), 0);
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        // Sans premier plan, le menu ne se fermerait pas au clic extérieur.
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
