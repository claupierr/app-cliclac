#![windows_subsystem = "windows"]
//! Cliclac: captures a screen region to the clipboard, already compressed.
use cliclac::{
    capture::{self, Region},
    clipboard,
    config::{self, Config},
    encode, naming, overlay, settings, startup, tray, wide,
};
use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    ptr::{null, null_mut},
};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::{
    Com::*, DataExchange::GetClipboardSequenceNumber, LibraryLoader::GetModuleHandleW, Threading::CreateMutexW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const WM_ALREADY: u32 = WM_APP + 2;
const TIMER_TRAY: usize = 1;

struct Last {
    data: Vec<u8>,
    name: String,
}

struct App {
    cfg: Config,
    path: PathBuf,
    last: Option<Last>,
    icon: HICON,
    tip: String,
    /// A failure to write the settings is reported only once.
    warned: bool,
    /// False as long as the settings file could be neither read nor backed up.
    writable: bool,
    /// Clipboard version after our last update.
    sequence: u32,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    /// A menu, selection, or settings window is open: each one pumps messages,
    /// and they must not overlap.
    static BUSY: Cell<bool> = const { Cell::new(false) };
    static TASKBAR: Cell<u32> = const { Cell::new(0) };
}

/// Brief access to the state. Never call a function that pumps messages in here.
fn app<R>(f: impl FnOnce(&mut App) -> R) -> R {
    APP.with(|a| f(a.borrow_mut().as_mut().expect("application is initialized")))
}

fn store(hwnd: HWND) {
    let err = app(|a| {
        if !a.writable {
            return None;
        }
        let e = a.cfg.store(&a.path).err();
        let first = !a.warned;
        a.warned = e.is_some();
        e.filter(|_| first)
    });
    if let Some(e) = err {
        tray::notify(hwnd, "Settings", &e, true);
    }
}

fn take(hwnd: HWND, again: bool) -> Result<(), String> {
    let (cfg, last_region) = app(|a| (a.cfg.clone(), a.cfg.last_region));
    let (img, region) = match last_region.filter(|_| again) {
        Some(r) => (capture::grab(r, cfg.show_pointer)?, r),
        None => {
            let screen = capture::virtual_screen();
            let frozen = capture::grab(screen, cfg.show_pointer)?;
            let Some(r) = overlay::select(&frozen, screen)? else {
                return Ok(());
            };
            let img = frozen.crop(r).ok_or("The region is empty.")?;
            (
                img,
                Region {
                    x: r.x + screen.x,
                    y: r.y + screen.y,
                    ..r
                },
            )
        }
    };
    let f = cfg.output();
    let name = naming::expand(&cfg.name_pattern, &naming::now(), f.extension());
    let data = encode::encode(&img, f)?;
    let put = clipboard::put(hwnd, &img, &data, f, &name);
    let tip = format!(
        "Cliclac: {} × {}, {}, {} KB",
        img.width,
        img.height,
        f.extension().to_uppercase(),
        data.len().div_ceil(1024)
    );
    tray::tip(hwnd, &tip);
    // Even if the clipboard failed, the capture can still be saved.
    let moved = app(|a| {
        a.last = Some(Last { data, name });
        a.tip = tip;
        a.sequence = unsafe { GetClipboardSequenceNumber() };
        a.cfg.last_region.replace(region) != Some(region)
    });
    if moved {
        store(hwnd);
    }
    put
}

fn save(hwnd: HWND) -> Result<(), String> {
    let path = app(|a| match &a.last {
        Some(l) => naming::save(&a.cfg.folder(), &l.name, &l.data).map(Some),
        None => Ok(None),
    })?;
    if let Some(p) = path {
        tray::notify(hwnd, "Capture saved", &p.display().to_string(), false);
    }
    Ok(())
}

fn register_hotkeys(hwnd: HWND) {
    let (a, b) = app(|a| (a.cfg.capture_hotkey, a.cfg.recapture_hotkey));
    let errors: Vec<String> = [(1, a), (2, b)]
        .into_iter()
        .filter_map(|(id, k)| config::register_hotkey(hwnd, id, k).err())
        .collect();
    if !errors.is_empty() {
        let text = format!(
            "{} Change it in the settings or close the other application.",
            errors.join(" ")
        );
        tray::notify(hwnd, "Hotkey unavailable", &text, true);
    }
}

fn open_settings(hwnd: HWND) {
    let cfg = app(|a| a.cfg.clone());
    settings::suspend_hotkeys(hwnd);
    match settings::show(hwnd, &cfg) {
        Some(c) => {
            app(|a| {
                a.cfg = c;
                a.warned = false;
                a.writable = true; // explicit choice by the user
            });
            store(hwnd);
        }
        None => register_hotkeys(hwnd),
    }
}

fn run(hwnd: HWND, command: usize) {
    let r = match command {
        tray::CAPTURE => take(hwnd, false),
        tray::RECAPTURE => take(hwnd, true),
        tray::SAVE => save(hwnd),
        tray::POINTER => {
            app(|a| a.cfg.show_pointer = !a.cfg.show_pointer);
            store(hwnd);
            Ok(())
        }
        tray::SETTINGS => {
            open_settings(hwnd);
            Ok(())
        }
        tray::QUIT => {
            unsafe { DestroyWindow(hwnd) };
            Ok(())
        }
        _ => Ok(()),
    };
    if let Err(e) = r {
        tray::notify(hwnd, "Cliclac", &e, true);
    }
}

fn exclusive(f: impl FnOnce()) {
    if !BUSY.replace(true) {
        f();
        BUSY.set(false);
    }
}

/// Brings the settings window to the front if it is open.
fn raise_settings() {
    unsafe {
        let d = FindWindowW(null(), wide("Cliclac Settings").as_ptr());
        if !d.is_null() {
            SetForegroundWindow(d);
        }
    }
}

fn add_icon(hwnd: HWND) {
    let (icon, tip) = app(|a| (a.icon, a.tip.clone()));
    // At sign-in, the taskbar may not be ready yet.
    if !tray::add(hwnd, icon, &tip) {
        unsafe { SetTimer(hwnd, TIMER_TRAY, 2000, None) };
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_HOTKEY => exclusive(|| run(hwnd, if wp == 1 { tray::CAPTURE } else { tray::RECAPTURE })),
        tray::WM_TRAY if lp as u32 == WM_LBUTTONDBLCLK => {
            if BUSY.get() {
                raise_settings();
            }
            exclusive(|| run(hwnd, tray::SETTINGS));
        }
        tray::WM_TRAY if lp as u32 == WM_RBUTTONUP => {
            if BUSY.get() {
                raise_settings();
            }
            exclusive(|| {
                let (cfg, can_save) = app(|a| (a.cfg.clone(), a.last.is_some()));
                let id = tray::menu(hwnd, &cfg, can_save);
                if id == tray::CAPTURE || id == tray::RECAPTURE {
                    // Let the menu fade out before reading the screen.
                    std::thread::sleep(std::time::Duration::from_millis(250));
                }
                run(hwnd, id);
            });
        }
        WM_ALREADY => tray::notify(
            hwnd,
            "Cliclac is already running",
            "Right-click its icon to open the menu.",
            false,
        ),
        WM_TIMER if wp == TIMER_TRAY => {
            KillTimer(hwnd, TIMER_TRAY);
            add_icon(hwnd);
        }
        WM_DESTROY => {
            tray::remove(hwnd);
            settings::suspend_hotkeys(hwnd);
            // A WebP still on the clipboard must remain pasteable.
            if GetClipboardSequenceNumber() != app(|a| a.sequence) {
                clipboard::clean_temp();
            }
            PostQuitMessage(0);
        }
        m if m != 0 && m == TASKBAR.get() => {
            KillTimer(hwnd, TIMER_TRAY);
            // Also sent when the display scale changes: the icon must be reloaded.
            let old = app(|a| std::mem::replace(&mut a.icon, tray::icon()));
            add_icon(hwnd);
            DestroyIcon(old);
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}

fn main() {
    unsafe {
        let class = wide("CliclacMain");
        let mutex = CreateMutexW(null(), 0, wide("Local\\CliclacSingleInstance").as_ptr());
        if !mutex.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
            PostMessageW(FindWindowW(class.as_ptr(), null()), WM_ALREADY, 0, 0);
            return;
        }
        CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        let path = config::path();
        let config::Loaded { cfg, warning, writable } = Config::load(&path);
        clipboard::clean_temp();
        APP.set(Some(App {
            cfg,
            path,
            last: None,
            icon: tray::icon(),
            tip: "Cliclac".into(),
            warned: false,
            writable,
            sequence: 0,
        }));
        TASKBAR.set(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()));

        let inst = GetModuleHandleW(null());
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(proc);
        wc.hInstance = inst;
        wc.lpszClassName = class.as_ptr();
        RegisterClassW(&wc);
        // Invisible but top-level window: "TaskbarCreated" is not sent to
        // message-only windows.
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("Cliclac").as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            inst,
            null(),
        );
        if hwnd.is_null() {
            config::error_box(null_mut(), "Cliclac could not start.");
            return;
        }
        add_icon(hwnd);
        startup::refresh();
        if let Some(w) = warning {
            tray::notify(hwnd, "Settings", &w, true);
        } else {
            store(hwnd);
        }
        register_hotkeys(hwnd);

        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}
