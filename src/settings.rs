//! Fenêtre des paramètres (boîte de dialogue 100 de assets/cliclac.rc).
use crate::{config::*, naming, startup, wide};
use std::ptr::{null, null_mut};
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

struct Dialog {
    /// Fenêtre principale, propriétaire des raccourcis.
    main: HWND,
    cfg: Config,
    ready: bool,
}

/// Ouvre la fenêtre. Les raccourcis doivent être suspendus avant l'appel, sinon
/// leurs touches n'arriveraient jamais aux champs de saisie.
/// Si l'utilisateur valide, les nouveaux raccourcis sont déjà inscrits.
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
    let v = SendDlgItemMessageW(h, id, HKM_GETHOTKEY, 0, 0) as u32;
    let m = v >> 8;
    Hotkey {
        vk: v as u8,
        shift: m & HOTKEYF_SHIFT != 0,
        ctrl: m & HOTKEYF_CONTROL != 0,
        alt: m & HOTKEYF_ALT != 0,
    }
}

unsafe fn set_hotkey(h: HWND, id: i32, k: Hotkey) {
    let on = |b: bool, m: u32| if b { m } else { 0 };
    let ext = matches!(k.vk as u16, VK_PRIOR..=VK_DOWN | VK_INSERT | VK_DELETE);
    let m = on(k.shift, HOTKEYF_SHIFT) | on(k.ctrl, HOTKEYF_CONTROL) | on(k.alt, HOTKEYF_ALT) | on(ext, HOTKEYF_EXT);
    SendDlgItemMessageW(h, id, HKM_SETHOTKEY, (k.vk as u32 | m << 8) as usize, 0);
}

unsafe fn kind(h: HWND) -> Kind {
    match SendDlgItemMessageW(h, FORMAT, CB_GETCURSEL, 0, 0) {
        1 => Kind::Png,
        2 => Kind::Webp,
        _ => Kind::Jpg,
    }
}

/// Reporte les champs d'image et de nom dans `c`.
unsafe fn read(h: HWND, c: &mut Config) {
    let q = text(h, QUALITY).parse::<u32>().unwrap_or(80).clamp(1, 100) as u8;
    match c.format {
        Kind::Jpg => c.qualite_jpg = q,
        Kind::Webp => c.qualite_webp = q,
        Kind::Png => {}
    }
    c.png_8_bits = SendDlgItemMessageW(h, COLORS, CB_GETCURSEL, 0, 0) == 0;
    c.nom = text(h, NAME).trim().to_string();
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
        c.qualite_webp
    } else {
        c.qualite_jpg
    };
    SendDlgItemMessageW(h, SPIN, UDM_SETPOS32, 0, q as isize);
    set_text(h, NOTE, match c.format {
        Kind::Jpg => "Idéal pour les photos, cartes et écrans chargés. PowerPoint garde l'image telle quelle.",
        Kind::Png => "Idéal pour le texte et les logiciels, souvent plus léger que le JPG dans ce cas. PowerPoint garde l'image telle quelle.",
        Kind::Webp => "À éviter pour PowerPoint, qui le convertit en PNG plus lourd. Utile pour le web et l'enregistrement.",
    });
}

unsafe fn preview(h: HWND, c: &Config) {
    let s = if naming::is_valid(&c.nom) {
        naming::expand(&c.nom, &naming::now(), c.output().extension())
    } else {
        "Nom vide ou caractère interdit : < > : \" / \\ | ? *".into()
    };
    set_text(h, PREVIEW, &s);
}

unsafe fn browse(h: HWND) {
    let title = wide("Dossier d'enregistrement des captures");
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

/// Vérifie puis applique. En cas d'erreur, renvoie le champ à corriger.
unsafe fn accept(h: HWND, d: &mut Dialog) -> Result<(), (i32, String)> {
    let mut c = d.cfg.clone();
    read(h, &mut c);
    c.touche_capture = hotkey(h, KEY_CAPTURE);
    c.touche_recapture = hotkey(h, KEY_RECAPTURE);
    for (id, k) in [(KEY_CAPTURE, c.touche_capture), (KEY_RECAPTURE, c.touche_recapture)] {
        if !k.is_safe() {
            return Err((
                id,
                format!(
                    "{} seul bloquerait la frappe normale. Ajoutez Ctrl ou Alt, ou prenez une touche F1 à F12.",
                    k.label()
                ),
            ));
        }
    }
    if c.touche_capture.vk != 0 && c.touche_capture == c.touche_recapture {
        return Err((KEY_RECAPTURE, "Les deux raccourcis sont identiques.".into()));
    }
    let folder = std::path::PathBuf::from(text(h, FOLDER).trim());
    let is_default = folder.as_os_str().is_empty() || folder == downloads();
    if !is_default && !(folder.is_absolute() && folder.is_dir()) {
        return Err((FOLDER, "Ce dossier n'existe pas.".into()));
    }
    c.dossier = if is_default {
        String::new()
    } else {
        folder.display().to_string()
    };
    if !naming::is_valid(&c.nom) {
        return Err((NAME, "Le nom est vide ou contient un caractère interdit.".into()));
    }
    let keys = [
        (KEY_CAPTURE, 1, c.touche_capture),
        (KEY_RECAPTURE, 2, c.touche_recapture),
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
        set_hotkey(h, KEY_CAPTURE, c.touche_capture);
        set_hotkey(h, KEY_RECAPTURE, c.touche_recapture);
        for (id, items) in [
            (FORMAT, &["JPG", "PNG", "WebP"][..]),
            (COLORS, &["256 (8 bits)", "Toutes (24 bits)"][..]),
        ] {
            for s in items {
                SendDlgItemMessageW(h, id, CB_ADDSTRING, 0, wide(s).as_ptr() as isize);
            }
        }
        SendDlgItemMessageW(h, FORMAT, CB_SETCURSEL, c.format as usize, 0);
        SendDlgItemMessageW(h, COLORS, CB_SETCURSEL, !c.png_8_bits as usize, 0);
        SendDlgItemMessageW(h, SPIN, UDM_SETRANGE32, 1, 100);
        SendDlgItemMessageW(h, QUALITY, EM_LIMITTEXT, 3, 0);
        set_text(h, FOLDER, &c.folder().display().to_string());
        set_text(h, NAME, &c.nom);
        CheckDlgButton(
            h,
            STARTUP,
            if startup::is_enabled() {
                BST_CHECKED
            } else {
                BST_UNCHECKED
            },
        );
        show_format(h, &c);
        preview(h, &c);
        (*d).ready = true;
        SetForegroundWindow(h);
        // Pas de focus initial sur un raccourci : la moindre touche le changerait.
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
            // Conserve la qualité saisie pour l'ancien format avant d'en changer.
            let mut c = (*d).cfg.clone();
            read(h, &mut c);
            c.format = kind(h);
            (*d).cfg = c.clone();
            show_format(h, &c);
            preview(h, &c);
        }
        (NAME, EN_CHANGE) => {
            let mut c = (*d).cfg.clone();
            c.nom = text(h, NAME).trim().to_string();
            preview(h, &c);
        }
        _ => return 0,
    }
    1
}
