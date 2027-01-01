//! Modèle de nom de fichier : YYYY MM DD hh nn ss et « .extension ».
use std::{
    fs::OpenOptions,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};
use windows_sys::Win32::{Foundation::SYSTEMTIME, System::SystemInformation::GetLocalTime};

pub const DEFAULT: &str = "YYYY-MM-DD hh-nn-ss - capture.extension";
const FORBIDDEN: &str = "<>:\"/\\|?*";

pub fn now() -> SYSTEMTIME {
    unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    }
}

pub fn is_valid(pattern: &str) -> bool {
    !pattern.trim().is_empty() && !pattern.chars().any(|c| FORBIDDEN.contains(c) || c.is_control())
}

pub fn expand(pattern: &str, t: &SYSTEMTIME, ext: &str) -> String {
    let stem = pattern.trim().strip_suffix(".extension").unwrap_or(pattern.trim());
    let mut out = String::new();
    let mut word = String::new();
    for c in stem.chars().chain(Some('\0')) {
        if c.is_alphabetic() {
            word.push(c);
            continue;
        }
        // Un mot n'est remplacé que s'il est entièrement fait de codes : les
        // « nn » d'« Année » ou les « ss » de « Passage » restent intacts.
        out += &codes(&word, t).unwrap_or_else(|| word.clone());
        word.clear();
        if c != '\0' {
            out.push(if FORBIDDEN.contains(c) || c.is_control() {
                '-'
            } else {
                c
            });
        }
    }
    format!("{out}.{ext}")
}

fn codes(mut w: &str, t: &SYSTEMTIME) -> Option<String> {
    let mut out = String::new();
    while !w.is_empty() {
        let (code, text) = [
            ("YYYY", format!("{:04}", t.wYear)),
            ("MM", format!("{:02}", t.wMonth)),
            ("DD", format!("{:02}", t.wDay)),
            ("hh", format!("{:02}", t.wHour)),
            ("nn", format!("{:02}", t.wMinute)),
            ("ss", format!("{:02}", t.wSecond)),
        ]
        .into_iter()
        .find(|(c, _)| w.starts_with(c))?;
        out += &text;
        w = &w[code.len()..];
    }
    Some(out)
}

/// Écrit sans jamais écraser : « nom.jpg », puis « nom (2).jpg », etc.
pub fn save(dir: &Path, name: &str, data: &[u8]) -> Result<PathBuf, String> {
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, ""));
    for n in 1..10_000 {
        let path = dir.join(if n == 1 {
            name.to_string()
        } else {
            format!("{stem} ({n}).{ext}")
        });
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut f) => {
                return f.write_all(data).map(|_| path.clone()).map_err(|e| {
                    drop(f);
                    let _ = std::fs::remove_file(&path);
                    format!("Écriture impossible : {e}")
                });
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("Écriture impossible dans {} : {e}", dir.display())),
        }
    }
    Err("Trop de fichiers portent déjà ce nom.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t() -> SYSTEMTIME {
        SYSTEMTIME {
            wYear: 2027,
            wMonth: 1,
            wDayOfWeek: 5,
            wDay: 2,
            wHour: 3,
            wMinute: 4,
            wSecond: 5,
            wMilliseconds: 0,
        }
    }

    #[test]
    fn modele() {
        assert_eq!(expand(DEFAULT, &t(), "jpg"), "2027-01-02 03-04-05 - capture.jpg");
        assert_eq!(expand("YYYYMMDD_hhnnss", &t(), "png"), "20270102_030405.png");
        assert_eq!(
            expand("Année Passage DD.extension", &t(), "webp"),
            "Année Passage 02.webp"
        );
        assert_eq!(expand("a/b:c", &t(), "jpg"), "a-b-c.jpg");
        assert!(is_valid(DEFAULT) && !is_valid("a/b") && !is_valid("  "));
    }

    #[test]
    fn jamais_ecraser() {
        let d = std::env::temp_dir().join(format!("cliclac_test_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let a = save(&d, "x.jpg", b"1").unwrap();
        let b = save(&d, "x.jpg", b"2").unwrap();
        assert_eq!(b.file_name().unwrap(), "x (2).jpg");
        assert_eq!(std::fs::read(a).unwrap(), b"1");
        std::fs::remove_dir_all(&d).unwrap();
        assert!(save(&d, "x.jpg", b"1").is_err());
    }
}
