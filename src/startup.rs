//! Lancement au démarrage, par l'entrée « Run » de l'utilisateur courant.
use crate::wide;
use std::ptr::null_mut;
use windows_sys::Win32::System::Registry::*;

const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
/// Le Gestionnaire des tâches note ici les programmes désactivés.
const APPROVED: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";
const NAME: &str = "Cliclac";

fn read(key: &str) -> Option<Vec<u8>> {
    unsafe {
        let (k, n) = (wide(key), wide(NAME));
        let mut len = 0u32;
        let flags = RRF_RT_REG_SZ | RRF_RT_REG_BINARY;
        if RegGetValueW(
            HKEY_CURRENT_USER,
            k.as_ptr(),
            n.as_ptr(),
            flags,
            null_mut(),
            null_mut(),
            &mut len,
        ) != 0
        {
            return None;
        }
        let mut b = vec![0u8; len as usize];
        let r = RegGetValueW(
            HKEY_CURRENT_USER,
            k.as_ptr(),
            n.as_ptr(),
            flags,
            null_mut(),
            b.as_mut_ptr() as _,
            &mut len,
        );
        b.truncate(len as usize);
        (r == 0).then_some(b)
    }
}

fn delete(key: &str) -> u32 {
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(NAME).as_ptr()) }
}

fn command() -> Vec<u16> {
    wide(&format!(
        "\"{}\"",
        std::env::current_exe().unwrap_or_default().display()
    ))
}

fn write() -> u32 {
    let c = command();
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            wide(RUN).as_ptr(),
            wide(NAME).as_ptr(),
            REG_SZ,
            c.as_ptr() as _,
            c.len() as u32 * 2,
        )
    }
}

pub fn is_enabled() -> bool {
    let disabled = read(APPROVED)
        .and_then(|b| b.first().copied())
        .is_some_and(|b| b & 1 == 1);
    read(RUN).is_some() && !disabled
}

pub fn set(on: bool) -> Result<(), String> {
    if on == is_enabled() {
        return Ok(());
    }
    delete(APPROVED);
    let r = if on { write() } else { delete(RUN) };
    if r == 0 {
        Ok(())
    } else {
        Err(format!(
            "Le lancement au démarrage n'a pas pu être modifié (erreur {r})."
        ))
    }
}

/// Corrige l'entrée si l'exécutable a été déplacé depuis.
pub fn refresh() {
    if let Some(cur) = read(RUN) {
        let want: Vec<u8> = command().iter().flat_map(|u| u.to_le_bytes()).collect();
        if cur != want {
            write();
        }
    }
}
