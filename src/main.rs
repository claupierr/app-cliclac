#![windows_subsystem = "windows"]
//! Cliclac : capture de zone vers un presse-papiers compressé.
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
    /// L'impossibilité d'écrire les réglages n'est signalée qu'une fois.
    warned: bool,
    /// Faux tant que le fichier de réglages n'a pas pu être lu ni copié.
    writable: bool,
    /// Version du presse-papiers après notre dernier dépôt.
    sequence: u32,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    /// Menu, sélection ou paramètres en cours : ils traitent les messages et
    /// ne doivent pas se superposer.
    static BUSY: Cell<bool> = const { Cell::new(false) };
    static TASKBAR: Cell<u32> = const { Cell::new(0) };
}

/// Accès bref à l'état. Ne jamais y appeler une fonction qui traite des messages.
fn app<R>(f: impl FnOnce(&mut App) -> R) -> R {
    APP.with(|a| f(a.borrow_mut().as_mut().expect("application initialisée")))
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
        tray::notify(hwnd, "Réglages", &e, true);
    }
}

fn take(hwnd: HWND, again: bool) -> Result<(), String> {
    let (cfg, zone) = app(|a| (a.cfg.clone(), a.cfg.derniere_zone));
    let (img, region) = match zone.filter(|_| again) {
        Some(r) => (capture::grab(r)?, r),
        None => {
            let screen = capture::virtual_screen();
            let frozen = capture::grab(screen)?;
            let Some(r) = overlay::select(&frozen, screen)? else {
                return Ok(());
            };
            let img = frozen.crop(r).ok_or("Zone vide.")?;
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
    let name = naming::expand(&cfg.nom, &naming::now(), f.extension());
    let data = encode::encode(&img, f)?;
    let put = clipboard::put(hwnd, &img, &data, f, &name);
    let tip = format!(
        "Cliclac : {} × {}, {}, {} Ko",
        img.width,
        img.height,
        f.extension().to_uppercase(),
        data.len().div_ceil(1024)
    );
    tray::tip(hwnd, &tip);
    // Même si le presse-papiers a échoué, la capture reste enregistrable.
    let moved = app(|a| {
        a.last = Some(Last { data, name });
        a.tip = tip;
        a.sequence = unsafe { GetClipboardSequenceNumber() };
        a.cfg.derniere_zone.replace(region) != Some(region)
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
        tray::notify(hwnd, "Capture enregistrée", &p.display().to_string(), false);
    }
    Ok(())
}

fn register_hotkeys(hwnd: HWND) {
    let (a, b) = app(|a| (a.cfg.touche_capture, a.cfg.touche_recapture));
    let errors: Vec<String> = [(1, a), (2, b)]
        .into_iter()
        .filter_map(|(id, k)| config::register_hotkey(hwnd, id, k).err())
        .collect();
    if !errors.is_empty() {
        let text = format!(
            "{} Changez-le dans les paramètres ou fermez l'autre application.",
            errors.join(" ")
        );
        tray::notify(hwnd, "Raccourci indisponible", &text, true);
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
                a.writable = true; // choix explicite de l'utilisateur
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

fn add_icon(hwnd: HWND) {
    let (icon, tip) = app(|a| (a.icon, a.tip.clone()));
    // À l'ouverture de session, la barre des tâches peut ne pas être prête.
    if !tray::add(hwnd, icon, &tip) {
        unsafe { SetTimer(hwnd, TIMER_TRAY, 2000, None) };
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_HOTKEY => exclusive(|| run(hwnd, if wp == 1 { tray::CAPTURE } else { tray::RECAPTURE })),
        tray::WM_TRAY if lp as u32 == WM_RBUTTONUP => {
            if BUSY.get() {
                let d = FindWindowW(null(), wide("Paramètres de Cliclac").as_ptr());
                if !d.is_null() {
                    SetForegroundWindow(d);
                }
            }
            exclusive(|| {
                let (cfg, can_save) = app(|a| (a.cfg.clone(), a.last.is_some()));
                let id = tray::menu(hwnd, &cfg, can_save);
                if id == tray::CAPTURE || id == tray::RECAPTURE {
                    // Laisse le menu disparaître avant de lire l'écran.
                    std::thread::sleep(std::time::Duration::from_millis(250));
                }
                run(hwnd, id);
            });
        }
        WM_ALREADY => tray::notify(
            hwnd,
            "Cliclac est déjà lancé",
            "Clic droit sur son icône pour ouvrir le menu.",
            false,
        ),
        WM_TIMER if wp == TIMER_TRAY => {
            KillTimer(hwnd, TIMER_TRAY);
            add_icon(hwnd);
        }
        WM_DESTROY => {
            tray::remove(hwnd);
            settings::suspend_hotkeys(hwnd);
            // Un WebP encore dans le presse-papiers doit rester collable.
            if GetClipboardSequenceNumber() != app(|a| a.sequence) {
                clipboard::clean_temp();
            }
            PostQuitMessage(0);
        }
        m if m != 0 && m == TASKBAR.get() => {
            KillTimer(hwnd, TIMER_TRAY);
            // Aussi envoyé quand l'échelle de l'écran change : icône à recharger.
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
        let mutex = CreateMutexW(null(), 0, wide("Local\\CliclacInstanceUnique").as_ptr());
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
        // Fenêtre invisible mais de premier niveau : « TaskbarCreated » n'est pas
        // envoyé aux fenêtres de type message.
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
            config::error_box(null_mut(), "Cliclac n'a pas pu démarrer.");
            return;
        }
        add_icon(hwnd);
        startup::refresh();
        if let Some(w) = warning {
            tray::notify(hwnd, "Réglages", &w, true);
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
