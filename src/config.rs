//! Réglages, conservés dans `cliclac.toml` à côté de l'exécutable.
use crate::{capture::Region, encode::Format, naming, wide};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    ptr::null_mut,
};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::UI::{Input::KeyboardAndMouse::*, Shell::*};

/// Raccourci ; `vk == 0` signifie « aucun ».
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

    /// Une lettre seule, prise partout dans Windows, empêcherait d'écrire.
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
            _ => None,
        }
    }

    fn join(self, shift: &str, key: String) -> String {
        let mut s = String::new();
        for (on, name) in [(self.ctrl, "Ctrl"), (self.alt, "Alt"), (self.shift, shift)] {
            if on {
                s += name;
                s.push('+');
            }
        }
        s + &key
    }

    /// Nom affiché à l'utilisateur, dans la langue de son clavier.
    pub fn label(self) -> String {
        if self.vk == 0 {
            return String::new();
        }
        let key = self.key_name().unwrap_or_else(|| unsafe {
            let sc = MapVirtualKeyW(self.vk as u32, MAPVK_VK_TO_VSC);
            let ext = matches!(self.vk as u16, VK_PRIOR..=VK_DOWN | VK_INSERT | VK_DELETE);
            let mut b = [0u16; 64];
            let n = GetKeyNameTextW(((sc << 16) | ((ext as u32) << 24)) as i32, b.as_mut_ptr(), 64);
            String::from_utf16_lossy(&b[..n.max(0) as usize])
        });
        self.join("Maj", key)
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
                "SHIFT" | "MAJ" => h.shift = true,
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
    let n: u16 = p.strip_prefix('F')?.parse().ok()?;
    (1..=24).contains(&n).then(|| (VK_F1 + n - 1) as u8)
}

impl Serialize for Hotkey {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        if self.vk == 0 {
            return s.serialize_str("");
        }
        s.serialize_str(&self.join("Shift", self.key_name().unwrap_or(format!("0x{:02X}", self.vk))))
    }
}

impl<'de> Deserialize<'de> for Hotkey {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Hotkey::parse(&s).ok_or_else(|| serde::de::Error::custom(format!("raccourci inconnu : {s}")))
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
    pub touche_capture: Hotkey,
    pub touche_recapture: Hotkey,
    pub format: Kind,
    pub qualite_jpg: u8,
    pub qualite_webp: u8,
    pub png_8_bits: bool,
    /// Vide : dossier Téléchargements de l'utilisateur.
    pub dossier: String,
    pub nom: String,
    // Une table doit rester en dernier dans un fichier TOML.
    pub derniere_zone: Option<Region>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            touche_capture: Hotkey::new(VK_F8, false),
            touche_recapture: Hotkey::new(VK_F8, true),
            format: Kind::Jpg,
            qualite_jpg: 80,
            qualite_webp: 80,
            png_8_bits: true,
            dossier: String::new(),
            nom: naming::DEFAULT.into(),
            derniere_zone: None,
        }
    }
}

/// Résultat de la lecture des réglages.
#[derive(Debug, PartialEq)]
pub struct Loaded {
    pub cfg: Config,
    /// Message à afficher.
    pub warning: Option<String>,
    /// Faux si réécrire le fichier détruirait des réglages non récupérés.
    pub writable: bool,
}

impl Config {
    pub fn output(&self) -> Format {
        match self.format {
            Kind::Jpg => Format::Jpg {
                quality: self.qualite_jpg,
            },
            Kind::Png => Format::Png {
                eight_bits: self.png_8_bits,
            },
            Kind::Webp => Format::Webp {
                quality: self.qualite_webp,
            },
        }
    }

    pub fn folder(&self) -> PathBuf {
        if self.dossier.trim().is_empty() {
            downloads()
        } else {
            self.dossier.trim().into()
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
                // Antivirus ou synchronisation : verrou en général très bref.
                Err(_) if tries < 5 => {
                    tries += 1;
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                Err(e) => {
                    let warning = Some(format!(
                        "cliclac.toml est illisible, réglages par défaut utilisés sans modifier le fichier. {e}"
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
            .map_err(|_| "Le fichier doit être en UTF-8.".to_string())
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
                    "copie dans cliclac.toml.bak"
                } else {
                    "fichier laissé intact"
                };
                let warning = Some(format!(
                    "cliclac.toml est invalide, réglages par défaut utilisés ({note}). {e}"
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
        // Écriture puis remplacement : une coupure ne laisse pas de fichier tronqué.
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, path)).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            format!("Réglages non enregistrés, ils ne valent que jusqu'à la fermeture. Le dossier de Cliclac est-il protégé en écriture ? ({e})")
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

/// Inscrit le raccourci ; échoue s'il appartient déjà à une autre application.
pub fn register_hotkey(hwnd: windows_sys::Win32::Foundation::HWND, id: i32, h: Hotkey) -> Result<(), String> {
    unsafe {
        UnregisterHotKey(hwnd, id);
        if h.vk != 0 && RegisterHotKey(hwnd, id, h.modifiers(), h.vk as u32) == 0 {
            return Err(format!("{} est déjà utilisé par une autre application.", h.label()));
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
    fn aller_retour() {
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
            touche_capture: Hotkey {
                vk: b'K',
                ctrl: true,
                alt: true,
                shift: false,
            },
            touche_recapture: Hotkey {
                vk: VK_HOME as u8,
                ctrl: true,
                alt: false,
                shift: true,
            },
            dossier: "C:\\L'équipe \"A\"".into(),
            derniere_zone: Some(Region {
                x: -5,
                y: 2,
                w: 3,
                h: 4,
            }),
            format: Kind::Webp,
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
        std::fs::write(&p, "format = 'jpg'\nqualite_jpg = 999").unwrap();
        let l = Config::load(&p);
        assert!(l.cfg == Config::default() && l.warning.is_some() && l.writable && d.join("cliclac.toml.bak").exists());
        // Enregistré en ANSI : signalé, jamais lu avec des accents abîmés.
        std::fs::write(&p, b"dossier = 'C:\\\xE9t\xE9'").unwrap();
        assert!(Config::load(&p).warning.is_some());
        // Fichier verrouillé par un autre programme : ne pas l'écraser ensuite.
        use std::os::windows::fs::OpenOptionsExt;
        let lock = std::fs::OpenOptions::new().read(true).share_mode(0).open(&p).unwrap();
        assert!(!Config::load(&p).writable);
        drop(lock);
        std::fs::write(&p, "qualite_jpg = 60").unwrap();
        assert_eq!(Config::load(&p).cfg.qualite_jpg, 60);
        std::fs::remove_dir_all(&d).unwrap();
        assert!(Config::default().store(&p).is_err());
    }

    #[test]
    fn raccourcis() {
        assert_eq!(Hotkey::parse("Shift+F8"), Some(Hotkey::new(VK_F8, true)));
        assert_eq!(Hotkey::parse("F25"), None);
        assert_eq!(Hotkey::parse("Ctrl"), None);
        assert!(!Hotkey::new(b'A' as u16, true).is_safe() && Hotkey::new(VK_F8, false).is_safe());
    }
}
