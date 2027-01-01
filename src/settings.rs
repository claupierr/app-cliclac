//! Settings window (dialog 100 in assets/cliclac.rc).
use crate::{config::*, naming, startup, wide};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicIsize, Ordering};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::{Com::CoTaskMemFree, LibraryLoader::GetModuleHandleW};
use windows_sys::Win32::UI::{Controls::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*};

const KEY_CAPTURE: i32 = 101;
const KEY_RECAPTURE: i32 = 102;
const FORMAT: i32 = 103;
const QUALITY: i32 = 104;
const SPIN: i32 = 105;
const COLORS: i32 = 106;
const FOLDER: i32 = 107;
const BROWSE: i32 = 108;
const NAME: i32 = 109;
const L_QUALITY: i32 = 110;
const L_COLORS: i32 = 111;
const NOTE: i32 = 112;
const PREVIEW: i32 = 113;
const STARTUP: i32 = 114;
const POINTER: i32 = 115;

struct Dialog {
    /// Main window, which owns the hotkeys.
    main: HWND,
    cfg: Config,
    ready: bool,
}

/// Opens the window. Hotkeys must be suspended before the call, otherwise
/// their keys would never reach the input fields.
/// If the user confirms, the new hotkeys are already registered.
pub fn show(main: HWND, cfg: &Config) -> Option<Config> {
    let mut d = Dialog {
        main,
        cfg: cfg.clone(),
        ready: false,
    };
    let r = unsafe {
        DialogBoxParamW(
            GetModuleHandleW(null()),
            100 as _,
            null_mut(),
            Some(proc),
            &mut d as *mut _ as isize,
        )
    };
    (r == IDOK as isize).then_some(d.cfg)
}

unsafe fn text(h: HWND, id: i32) -> String {
    let c = GetDlgItem(h, id);
    let mut b = vec![0u16; GetWindowTextLengthW(c) as usize + 1];
    let n = GetWindowTextW(c, b.as_mut_ptr(), b.len() as i32);
    String::from_utf16_lossy(&b[..n as usize])
}

unsafe fn set_text(h: HWND, id: i32, s: &str) {
    SetDlgItemTextW(h, id, wide(s).as_ptr());
}

unsafe fn hotkey(h: HWND, id: i32) -> Hotkey {
    Hotkey::unpack(GetWindowLongPtrW(GetDlgItem(h, id), GWLP_USERDATA))
}

unsafe fn show_hotkey(field: HWND, k: Hotkey) {
    SetWindowLongPtrW(field, GWLP_USERDATA, k.pack());
    let label = if k.vk == 0 { "None".into() } else { k.label() };
    SetWindowTextW(field, wide(&label).as_ptr());
}

/// Standard window procedure of text fields, called by `hotkey_proc`.
static EDIT_PROC: AtomicIsize = AtomicIsize::new(0);

/// Turns a text field into a hotkey field. The Windows hotkey control is not
/// used because it names keys in the system language.
unsafe fn init_hotkey(h: HWND, id: i32, k: Hotkey) {
    let field = GetDlgItem(h, id);
    show_hotkey(field, k);
    EDIT_PROC.store(
        SetWindowLongPtrW(field, GWLP_WNDPROC, hotkey_proc as *const () as isize),
        Ordering::Relaxed,
    );
}

unsafe extern "system" fn hotkey_proc(field: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let down = |k: u16| GetKeyState(k as i32) < 0;
    let (shift, ctrl, alt) = (down(VK_SHIFT), down(VK_CONTROL), down(VK_MENU));
    let bare = !shift && !ctrl && !alt;
    let key = wp as u16;
    match msg {
        WM_GETDLGCODE => {
            // Tab, Enter, and Esc keep their usual role in the dialog.
            let usual = matches!(key, VK_TAB | VK_RETURN | VK_ESCAPE) && !ctrl && !alt;
            return if usual { DLGC_WANTCHARS } else { DLGC_WANTALLKEYS } as LRESULT;
        }
        WM_SYSKEYDOWN if key == VK_F4 && alt && !ctrl && !shift => {}
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            match key {
                VK_SHIFT | VK_CONTROL | VK_MENU | VK_CAPITAL | VK_NUMLOCK | VK_LWIN | VK_RWIN | VK_PROCESSKEY
                | VK_PACKET => {}
                VK_BACK | VK_DELETE if bare => show_hotkey(field, Hotkey::unpack(0)),
                _ => show_hotkey(
                    field,
                    Hotkey {
                        vk: key as u8,
                        shift,
                        ctrl,
                        alt,
                    },
                ),
            }
            return 0;
        }
        // Windows only reports the release of Print Screen.
        WM_KEYUP | WM_SYSKEYUP if key == VK_SNAPSHOT => {
            show_hotkey(
                field,
                Hotkey {
                    vk: key as u8,
                    shift,
                    ctrl,
                    alt,
                },
            );
            return 0;
        }
        WM_CHAR | WM_SYSCHAR | WM_PASTE | WM_CUT | WM_CLEAR | WM_CONTEXTMENU => return 0,
        _ => {}
    }
    let edit: WNDPROC = std::mem::transmute(EDIT_PROC.load(Ordering::Relaxed));
    CallWindowProcW(edit, field, msg, wp, lp)
}

unsafe fn kind(h: HWND) -> Kind {
    match SendDlgItemMessageW(h, FORMAT, CB_GETCURSEL, 0, 0) {
        1 => Kind::Png,
        2 => Kind::Webp,
        _ => Kind::Jpg,
    }
}

/// Copies the image and name fields into `c`.
unsafe fn read(h: HWND, c: &mut Config) {
    // An empty field keeps the previous quality.
    if let Ok(q) = text(h, QUALITY).parse::<u32>() {
        let q = q.clamp(1, 100) as u8;
        match c.format {
            Kind::Jpg => c.jpg_quality = q,
            Kind::Webp => c.webp_quality = q,
            Kind::Png => {}
        }
    }
    c.png_8_bit = SendDlgItemMessageW(h, COLORS, CB_GETCURSEL, 0, 0) == 0;
    c.show_pointer = IsDlgButtonChecked(h, POINTER) == BST_CHECKED;
    c.name_pattern = text(h, NAME).trim().to_string();
}

unsafe fn check(h: HWND, id: i32, on: bool) {
    CheckDlgButton(h, id, if on { BST_CHECKED } else { BST_UNCHECKED });
}

unsafe fn show_format(h: HWND, c: &Config) {
    let png = c.format == Kind::Png;
    for (id, on) in [
        (QUALITY, !png),
        (SPIN, !png),
        (L_QUALITY, !png),
        (COLORS, png),
        (L_COLORS, png),
    ] {
        ShowWindow(GetDlgItem(h, id), if on { SW_SHOW } else { SW_HIDE });
    }
    let q = if c.format == Kind::Webp {
        c.webp_quality
    } else {
        c.jpg_quality
    };
    SendDlgItemMessageW(h, SPIN, UDM_SETPOS32, 0, q as isize);
    set_text(
        h,
        NOTE,
        match c.format {
            Kind::Jpg => "Best for photos, maps, and busy screens. PowerPoint keeps the image as is.",
            Kind::Png => {
                "Best for text and software, where it is often smaller than JPG. PowerPoint keeps the image as is."
            }
            Kind::Webp => {
                "Avoid for PowerPoint, which converts it to a larger PNG. Useful for the web and for saving files."
            }
        },
    );
}

unsafe fn preview(h: HWND, c: &Config) {
    let s = if naming::is_valid(&c.name_pattern) {
        naming::expand(&c.name_pattern, &naming::now(), c.output().extension())
    } else {
        "Empty name or character not allowed: < > : \" / \\ | ? *".into()
    };
    set_text(h, PREVIEW, &s);
}

unsafe fn browse(h: HWND) {
    let title = wide("Folder for saved captures");
    let start = wide(&text(h, FOLDER));
    unsafe extern "system" fn init(h: HWND, msg: u32, _: LPARAM, data: LPARAM) -> i32 {
        if msg == BFFM_INITIALIZED {
            SendMessageW(h, BFFM_SETSELECTIONW, 1, data);
        }
        0
    }
    let bi = BROWSEINFOW {
        hwndOwner: h,
        pidlRoot: null_mut(),
        pszDisplayName: null_mut(),
        lpszTitle: title.as_ptr(),
        ulFlags: BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE,
        lpfn: Some(init),
        lParam: start.as_ptr() as isize,
        iImage: 0,
    };
    let id = SHBrowseForFolderW(&bi);
    if !id.is_null() {
        let mut b = [0u16; 1024];
        if SHGetPathFromIDListEx(id, b.as_mut_ptr(), b.len() as u32, 0) != 0 {
            SetDlgItemTextW(h, FOLDER, b.as_ptr());
        }
        CoTaskMemFree(id as _);
    }
}

/// Checks, then applies. On error, returns the field to fix.
unsafe fn accept(h: HWND, d: &mut Dialog) -> Result<(), (i32, String)> {
    let mut c = d.cfg.clone();
    read(h, &mut c);
    c.capture_hotkey = hotkey(h, KEY_CAPTURE);
    c.recapture_hotkey = hotkey(h, KEY_RECAPTURE);
    for (id, k) in [(KEY_CAPTURE, c.capture_hotkey), (KEY_RECAPTURE, c.recapture_hotkey)] {
        if !k.is_safe() {
            return Err((
                id,
                format!(
                    "{} alone would block normal typing. Add Ctrl or Alt, or use a key from F1 to F12.",
                    k.label()
                ),
            ));
        }
    }
    if c.capture_hotkey.vk != 0 && c.capture_hotkey == c.recapture_hotkey {
        return Err((KEY_RECAPTURE, "Both hotkeys are the same.".into()));
    }
    let folder = std::path::PathBuf::from(text(h, FOLDER).trim());
    let is_default = folder.as_os_str().is_empty() || folder == downloads();
    if !is_default && !(folder.is_absolute() && folder.is_dir()) {
        return Err((FOLDER, "This folder does not exist.".into()));
    }
    c.folder = if is_default {
        String::new()
    } else {
        folder.display().to_string()
    };
    if !naming::is_valid(&c.name_pattern) {
        return Err((
            NAME,
            "The name is empty or contains a character that is not allowed.".into(),
        ));
    }
    let keys = [
        (KEY_CAPTURE, 1, c.capture_hotkey),
        (KEY_RECAPTURE, 2, c.recapture_hotkey),
    ];
    for (field, id, k) in keys {
        if let Err(e) = register_hotkey(d.main, id, k) {
            suspend_hotkeys(d.main);
            return Err((field, e));
        }
    }
    if let Err(e) = startup::set(IsDlgButtonChecked(h, STARTUP) == BST_CHECKED) {
        suspend_hotkeys(d.main);
        return Err((STARTUP, e));
    }
    d.cfg = c;
    Ok(())
}

pub fn suspend_hotkeys(main: HWND) {
    unsafe {
        UnregisterHotKey(main, 1);
        UnregisterHotKey(main, 2);
    }
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> isize {
    if msg == WM_INITDIALOG {
        SetWindowLongPtrW(h, GWLP_USERDATA, lp);
        let d = lp as *mut Dialog;
        let c = (*d).cfg.clone();
        let inst = GetModuleHandleW(null());
        for (size, metric) in [(ICON_SMALL, SM_CXSMICON), (ICON_BIG, SM_CXICON)] {
            let s = GetSystemMetrics(metric);
            let i = LoadImageW(inst, 1 as _, IMAGE_ICON, s, s, LR_SHARED);
            SendMessageW(h, WM_SETICON, size as usize, i as isize);
        }
        init_hotkey(h, KEY_CAPTURE, c.capture_hotkey);
        init_hotkey(h, KEY_RECAPTURE, c.recapture_hotkey);
        for (id, items) in [
            (FORMAT, &["JPG", "PNG", "WebP"][..]),
            (COLORS, &["256 (8-bit)", "All (24-bit)"][..]),
        ] {
            for s in items {
                SendDlgItemMessageW(h, id, CB_ADDSTRING, 0, wide(s).as_ptr() as isize);
            }
        }
        SendDlgItemMessageW(h, FORMAT, CB_SETCURSEL, c.format as usize, 0);
        SendDlgItemMessageW(h, COLORS, CB_SETCURSEL, !c.png_8_bit as usize, 0);
        SendDlgItemMessageW(h, SPIN, UDM_SETRANGE32, 1, 100);
        SendDlgItemMessageW(h, QUALITY, EM_LIMITTEXT, 3, 0);
        set_text(h, FOLDER, &c.folder().display().to_string());
        set_text(h, NAME, &c.name_pattern);
        check(h, POINTER, c.show_pointer);
        check(h, STARTUP, startup::is_enabled());
        show_format(h, &c);
        preview(h, &c);
        (*d).ready = true;
        SetForegroundWindow(h);
        // No initial focus on a hotkey field: any key press would change it.
        SetFocus(GetDlgItem(h, IDOK));
        return 0;
    }
    let d = GetWindowLongPtrW(h, GWLP_USERDATA) as *mut Dialog;
    if msg != WM_COMMAND || d.is_null() || !(*d).ready {
        return 0;
    }
    match ((wp & 0xFFFF) as i32, (wp >> 16) as u32) {
        (IDOK, _) => match accept(h, &mut *d) {
            Ok(()) => {
                EndDialog(h, IDOK as isize);
            }
            Err((field, e)) => {
                error_box(h, &e);
                SetFocus(GetDlgItem(h, field));
            }
        },
        (IDCANCEL, _) => {
            EndDialog(h, IDCANCEL as isize);
        }
        (BROWSE, _) => browse(h),
        (FORMAT, CBN_SELCHANGE) => {
            // Keep the quality entered for the old format before switching.
            let mut c = (*d).cfg.clone();
            read(h, &mut c);
            c.format = kind(h);
            (*d).cfg = c.clone();
            show_format(h, &c);
            preview(h, &c);
        }
        (NAME, EN_CHANGE) => {
            let mut c = (*d).cfg.clone();
            c.name_pattern = text(h, NAME).trim().to_string();
            preview(h, &c);
        }
        _ => return 0,
    }
    1
}
