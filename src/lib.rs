pub mod capture;
pub mod clipboard;
pub mod config;
pub mod encode;
pub mod naming;
pub mod overlay;
pub mod settings;
pub mod startup;
pub mod tray;

/// Chaîne UTF-16 terminée par zéro, pour les API Win32.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Copie `s` dans un champ Win32 de taille fixe, tronquée et terminée par zéro.
pub fn copy_wide(dst: &mut [u16], s: &str) {
    let n = dst.len() - 1;
    dst.fill(0);
    for (d, u) in dst[..n].iter_mut().zip(s.encode_utf16()) {
        *d = u;
    }
}
