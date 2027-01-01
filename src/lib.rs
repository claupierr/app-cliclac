pub mod capture;
pub mod clipboard;
pub mod config;
pub mod encode;
pub mod naming;
pub mod overlay;
pub mod settings;
pub mod startup;
pub mod tray;

/// Null-terminated UTF-16 string for the Win32 API.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Copies `s` into a fixed-size Win32 field, truncated and null-terminated.
pub fn copy_wide(dst: &mut [u16], s: &str) {
    let n = dst.len() - 1;
    dst.fill(0);
    for (d, u) in dst[..n].iter_mut().zip(s.encode_utf16()) {
        *d = u;
    }
}
