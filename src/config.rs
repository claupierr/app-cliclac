//! Settings, stored in `cliclac.toml` next to the executable.
use crate::{capture::Region, encode::Format, naming, wide};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    ptr::null_mut,
};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::UI::{Input::KeyboardAndMouse::*, Shell::*};

const NAMED_KEYS: &[(u16, &str)] = &[
    (VK_BACK, "Backspace"),
    (VK_TAB, "Tab"),
    (VK_RETURN, "Enter"),
    (VK_PAUSE, "Pause"),
    (VK_ESCAPE, "Esc"),
    (VK_SPACE, "Space"),
    (VK_PRIOR, "PageUp"),
    (VK_NEXT, "PageDown"),
    (VK_END, "End"),
    (VK_HOME, "Home"),
    (VK_LEFT, "Left"),
    (VK_UP, "Up"),
    (VK_RIGHT, "Right"),
    (VK_DOWN, "Down"),
    (VK_SNAPSHOT, "PrintScreen"),
    (VK_INSERT, "Insert"),
    (VK_DELETE, "Delete"),
    (VK_SCROLL, "ScrollLock"),
    (VK_NUMPAD0, "Num0"),
    (VK_NUMPAD1, "Num1"),
    (VK_NUMPAD2, "Num2"),
    (VK_NUMPAD3, "Num3"),
    (VK_NUMPAD4, "Num4"),
    (VK_NUMPAD5, "Num5"),
    (VK_NUMPAD6, "Num6"),
    (VK_NUMPAD7, "Num7"),
    (VK_NUMPAD8, "Num8"),
    (VK_NUMPAD9, "Num9"),
    (VK_MULTIPLY, "NumMultiply"),
    (VK_ADD, "NumPlus"),
    (VK_SUBTRACT, "NumMinus"),
    (VK_DECIMAL, "NumDecimal"),
    (VK_DIVIDE, "NumDivide"),
];

/// Hotkey; `vk == 0` means "none".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hotkey {
    pub vk: u8,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

impl Hotkey {
    pub const fn new(vk: u16, shift: bool) -> Self {
        Hotkey {
            vk: vk as u8,
            ctrl: false,
            alt: false,
            shift,
        }
    }

    /// A bare letter, taken over across Windows, would make typing impossible.
    pub fn is_safe(self) -> bool {
        let special = (VK_F1..=VK_F24).contains(&(self.vk as u16))
            || [VK_PAUSE, VK_SCROLL, VK_SNAPSHOT].contains(&(self.vk as u16));
        self.vk == 0 || self.ctrl || self.alt || special
    }

    pub fn modifiers(self) -> u32 {
        let on = |b: bool, m: u32| if b { m } else { 0 };
        on(self.ctrl, MOD_CONTROL) | on(self.alt, MOD_ALT) | on(self.shift, MOD_SHIFT) | MOD_NOREPEAT
    }

    fn key_name(self) -> Option<String> {
        match self.vk as u16 {
            k @ VK_F1..=VK_F24 => Some(format!("F{}", k - VK_F1 + 1)),
            k @ (0x30..=0x39 | 0x41..=0x5A) => Some((k as u8 as char).to_string()),
            k => NAMED_KEYS.iter().find(|n| n.0 == k).map(|n| n.1.to_string()),
        }
    }

    fn join(self, key: String) -> String {
        let mut s = String::new();
        for (on, name) in [(self.ctrl, "Ctrl"), (self.alt, "Alt"), (self.shift, "Shift")] {
            if on {
                s += name;
                s.push('+');
            }
        }
        s + &key
    }

    /// Name shown to the user, always in English (Windows would translate it).
    pub fn label(self) -> String {
        if self.vk == 0 {
            return String::new();
        }
        let key = self.key_name().unwrap_or_else(|| {
            // Punctuation keys depend on the keyboard layout.
            let c = unsafe { MapVirtualKeyW(self.vk as u32, MAPVK_VK_TO_CHAR) } & 0xFFFF;
            let c = char::from_u32(c).filter(|c| !c.is_control() && !c.is_whitespace());
            c.map_or_else(|| format!("0x{:02X}", self.vk), |c| c.to_string())
        });
        self.join(key)
    }

    /// Single-integer form, used to store the value in a window.
    pub fn pack(self) -> isize {
        self.vk as isize | (self.shift as isize) << 8 | (self.ctrl as isize) << 9 | (self.alt as isize) << 10
    }

    pub fn unpack(v: isize) -> Self {
        Hotkey {
            vk: v as u8,
            shift: v & 0x100 != 0,
            ctrl: v & 0x200 != 0,
            alt: v & 0x400 != 0,
        }
    }

    fn parse(s: &str) -> Option<Self> {
        let mut h = Hotkey::new(0, false);
        if s.trim().is_empty() {
            return Some(h);
        }
        for p in s.split('+').map(|p| p.trim().to_ascii_uppercase()) {
            match p.as_str() {
                "CTRL" => h.ctrl = true,
                "ALT" => h.alt = true,
                "SHIFT" => h.shift = true,
                _ if h.vk != 0 => return None,
                _ => h.vk = key_code(&p)?,
            }
        }
        (h.vk != 0).then_some(h)
    }
}

fn key_code(p: &str) -> Option<u8> {
    if let Some(x) = p.strip_prefix("0X") {
        return u8::from_str_radix(x, 16).ok().filter(|v| *v != 0);
    }
    if let (1, Some(c)) = (p.len(), p.bytes().next()) {
        return c.is_ascii_alphanumeric().then_some(c);
    }
    if let Some(k) = NAMED_KEYS.iter().find(|k| k.1.eq_ignore_ascii_case(p)) {
        return Some(k.0 as u8);
    }
    let n: u16 = p.strip_prefix('F')?.parse().ok()?;
    (1..=24).contains(&n).then(|| (VK_F1 + n - 1) as u8)
}

impl Serialize for Hotkey {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        if self.vk == 0 {
            return s.serialize_str("");
        }
        s.serialize_str(&self.join(self.key_name().unwrap_or(format!("0x{:02X}", self.vk))))
    }
}

impl<'de> Deserialize<'de> for Hotkey {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Hotkey::parse(&s).ok_or_else(|| serde::de::Error::custom(format!("unknown hotkey: {s}")))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Jpg,
    Png,
    Webp,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub capture_hotkey: Hotkey,
    pub recapture_hotkey: Hotkey,
    pub format: Kind,
    pub jpg_quality: u8,
    pub webp_quality: u8,
    pub png_8_bit: bool,
    pub show_pointer: bool,
    /// Empty: the user's Downloads folder.
    pub folder: String,
    pub name_pattern: String,
    // A table must come last in a TOML file.
    pub last_region: Option<Region>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            capture_hotkey: Hotkey::new(VK_F8, false),
            recapture_hotkey: Hotkey::new(VK_F8, true),
            format: Kind::Jpg,
            jpg_quality: 90,
            webp_quality: 80,
            png_8_bit: true,
            show_pointer: false,
            folder: String::new(),
            name_pattern: naming::DEFAULT.into(),
            last_region: None,
        }
    }
}

/// Result of reading the settings.
#[derive(Debug, PartialEq)]
pub struct Loaded {
    pub cfg: Config,
    /// Message to show.
    pub warning: Option<String>,
    /// False if rewriting the file would destroy settings that were not recovered.
    pub writable: bool,
}

impl Config {
    pub fn output(&self) -> Format {
        match self.format {
            Kind::Jpg => Format::Jpg {
                quality: self.jpg_quality,
            },
            Kind::Png => Format::Png {
                eight_bits: self.png_8_bit,
            },
            Kind::Webp => Format::Webp {
                quality: self.webp_quality,
            },
        }
    }

    pub fn folder(&self) -> PathBuf {
        if self.folder.trim().is_empty() {
            downloads()
        } else {
            self.folder.trim().into()
        }
    }

    pub fn load(path: &Path) -> Loaded {
        let mut tries = 0;
        let bytes = loop {
            match std::fs::read(path) {
                Ok(b) => break b,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    return Loaded {
                        cfg: Config::default(),
                        warning: None,
                        writable: true,
                    };
                }
                // Antivirus or sync client: the lock is usually very short.
                Err(_) if tries < 5 => {
                    tries += 1;
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                Err(e) => {
                    let warning = Some(format!(
                        "cliclac.toml could not be read. Using default settings and leaving the file untouched. {e}"
                    ));
                    return Loaded {
                        cfg: Config::default(),
                        warning,
                        writable: false,
                    };
                }
            }
        };
        let parsed = String::from_utf8(bytes)
            .map_err(|_| "The file must be UTF-8.".to_string())
            .and_then(|t| basic_toml::from_str(t.trim_start_matches('\u{feff}')).map_err(|e| e.to_string()));
        match parsed {
            Ok(cfg) => Loaded {
                cfg,
                warning: None,
                writable: true,
            },
            Err(e) => {
                let saved = std::fs::copy(path, path.with_extension("toml.bak")).is_ok();
                let note = if saved {
                    "copy saved as cliclac.toml.bak"
                } else {
                    "file left untouched"
                };
                let warning = Some(format!(
                    "cliclac.toml is not valid. Using default settings ({note}). {e}"
                ));
                Loaded {
                    cfg: Config::default(),
                    warning,
                    writable: saved,
                }
            }
        }
    }

    pub fn store(&self, path: &Path) -> Result<(), String> {
        let text = basic_toml::to_string(self).map_err(|e| e.to_string())?;
        // Write, then replace: an interruption never leaves a truncated file.
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, path)).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            format!("Settings were not saved and will be lost when Cliclac closes. Is its folder write-protected? ({e})")
        })
    }
}

pub fn path() -> PathBuf {
    std::env::current_exe()
        .unwrap_or_default()
        .with_file_name("cliclac.toml")
}

pub fn downloads() -> PathBuf {
    use std::os::windows::ffi::OsStringExt;
    unsafe {
        let mut p = null_mut();
        let hr = SHGetKnownFolderPath(&FOLDERID_Downloads, 0, null_mut(), &mut p);
        let out = if hr == 0 {
            let n = (0..).take_while(|&i| *p.add(i) != 0).count();
            std::ffi::OsString::from_wide(std::slice::from_raw_parts(p, n)).into()
        } else {
            std::env::temp_dir()
        };
        CoTaskMemFree(p as _);
        out
    }
}

/// Registers the hotkey; fails if another application already owns it.
pub fn register_hotkey(hwnd: windows_sys::Win32::Foundation::HWND, id: i32, h: Hotkey) -> Result<(), String> {
    unsafe {
        UnregisterHotKey(hwnd, id);
        if h.vk != 0 && RegisterHotKey(hwnd, id, h.modifiers(), h.vk as u32) == 0 {
            return Err(format!("{} is already used by another application.", h.label()));
        }
        Ok(())
    }
}

pub fn error_box(owner: windows_sys::Win32::Foundation::HWND, text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        MessageBoxW(
            owner,
            wide(text).as_ptr(),
            wide("Cliclac").as_ptr(),
            MB_OK | MB_ICONWARNING,
        )
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let d = std::env::temp_dir().join(format!("cliclac_cfg_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("cliclac.toml");
        assert_eq!(
            Config::load(&p),
            Loaded {
                cfg: Config::default(),
                warning: None,
                writable: true
            }
        );
        let c = Config {
            capture_hotkey: Hotkey {
                vk: b'K',
                ctrl: true,
                alt: true,
                shift: false,
            },
            recapture_hotkey: Hotkey {
                vk: VK_HOME as u8,
                ctrl: true,
                alt: false,
                shift: true,
            },
            folder: "C:\\José's \"A\"".into(),
            last_region: Some(Region {
                x: -5,
                y: 2,
                w: 3,
                h: 4,
            }),
            format: Kind::Webp,
            show_pointer: true,
            ..Config::default()
        };
        c.store(&p).unwrap();
        assert_eq!(
            Config::load(&p),
            Loaded {
                cfg: c,
                warning: None,
                writable: true
            }
        );
        std::fs::write(&p, "format = 'jpg'\njpg_quality = 999").unwrap();
        let l = Config::load(&p);
        assert!(l.cfg == Config::default() && l.warning.is_some() && l.writable && d.join("cliclac.toml.bak").exists());
        // Saved as ANSI: reported, never read with damaged characters.
        std::fs::write(&p, b"folder = 'C:\\\xE9t\xE9'").unwrap();
        assert!(Config::load(&p).warning.is_some());
        // Locked by another program: it must not be overwritten afterwards.
        use std::os::windows::fs::OpenOptionsExt;
        let lock = std::fs::OpenOptions::new().read(true).share_mode(0).open(&p).unwrap();
        assert!(!Config::load(&p).writable);
        drop(lock);
        std::fs::write(&p, "jpg_quality = 60").unwrap();
        // Settings missing from an older file get their default value.
        assert_eq!(
            Config::load(&p).cfg,
            Config {
                jpg_quality: 60,
                ..Config::default()
            }
        );
        std::fs::remove_dir_all(&d).unwrap();
        assert!(Config::default().store(&p).is_err());
    }

    #[test]
    fn defaults() {
        let c = Config::default();
        assert_eq!(c.output(), Format::Jpg { quality: 90 });
        assert!(!c.show_pointer);
    }

    #[test]
    fn hotkeys() {
        assert_eq!(Hotkey::parse("Shift+F8"), Some(Hotkey::new(VK_F8, true)));
        assert_eq!(Hotkey::parse("F25"), None);
        let h = Hotkey {
            vk: VK_SNAPSHOT as u8,
            ctrl: true,
            alt: false,
            shift: true,
        };
        assert_eq!(h.label(), "Ctrl+Shift+PrintScreen");
        assert_eq!(Hotkey::parse(&h.label()), Some(h));
        assert_eq!(Hotkey::unpack(h.pack()), h);
        assert_eq!(Hotkey::parse("Ctrl"), None);
        assert!(!Hotkey::new(b'A' as u16, true).is_safe() && Hotkey::new(VK_F8, false).is_safe());
    }
}
