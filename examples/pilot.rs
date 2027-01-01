//! Pilot: puts a capture on the clipboard using a given variant.
//! usage: pilot <variant> <x> <y> <width> <height> <folder>
use cliclac::{capture::*, clipboard::*, encode::*, wide};
use std::ptr::{null, null_mut};
use windows_sys::Win32::UI::{HiDpi::*, WindowsAndMessaging::*};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n = |i: usize| a[i].parse::<i32>().unwrap();
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let region = Region {
        x: n(2),
        y: n(3),
        w: n(4),
        h: n(5),
    };
    let img = grab(region, false).unwrap();
    let base = a[1].trim_end_matches("_444");
    let (fmt, ext) = match base.split('-').next().unwrap() {
        "png8" => (Format::Png { eight_bits: true }, "png"),
        "png24" => (Format::Png { eight_bits: false }, "png"),
        "webp" => (Format::Webp { quality: 80 }, "webp"),
        _ => (Format::Jpg { quality: 80 }, "jpg"),
    };
    let t = std::time::Instant::now();
    let data = if a[1].ends_with("_444") {
        jpg(&img, 80, false)
    } else {
        encode(&img, fmt)
    }
    .unwrap();
    let ms = t.elapsed().as_millis();
    let file = std::path::Path::new(&a[6]).join(format!("{}.{ext}", a[1]));
    std::fs::write(&file, &data).unwrap();
    let items: Vec<(u32, Vec<u8>)> = base
        .split('-')
        .skip(1)
        .map(|k| match k {
            "jfif" => (register("JFIF"), data.clone()),
            "png" => (register("PNG"), data.clone()),
            "mime" => (register(&format!("image/{ext}")), data.clone()),
            "dib" => (CF_DIB, dib(&img)),
            "drop" => (CF_HDROP, hdrop(&file)),
            _ => panic!("format {k}"),
        })
        .collect();
    unsafe {
        let w = CreateWindowExW(
            0,
            wide("STATIC").as_ptr(),
            null(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            null_mut(),
            null_mut(),
            null(),
        );
        set(w, &items).unwrap();
    }
    println!("{} bytes, {ms} ms", data.len());
}
