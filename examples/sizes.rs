//! Compares format sizes. usage: sizes <raw BGRX file> <width> <height>
use cliclac::{capture::Image, encode::*};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let img = Image {
        width: a[2].parse().unwrap(),
        height: a[3].parse().unwrap(),
        bgrx: std::fs::read(&a[1]).unwrap(),
    };
    for (n, f) in [
        ("PNG 24-bit", Format::Png { eight_bits: false }),
        ("PNG 8-bit", Format::Png { eight_bits: true }),
        ("JPG 80", Format::Jpg { quality: 80 }),
        ("WebP 80", Format::Webp { quality: 80 }),
    ] {
        println!("{n:12} {:>6} Ko", encode(&img, f).unwrap().len() / 1024);
    }
}
