//! Encode puis relit chaque format.
use cliclac::{capture::*, encode::*};

fn sample(w: u32, h: u32) -> Image {
    let mut bgrx = Vec::new();
    for y in 0..h {
        for x in 0..w {
            // Fond blanc à gauche, dégradé riche à droite.
            bgrx.extend(if x < w / 2 {
                [255, 255, 255, 0]
            } else {
                [(x * 3) as u8, (y * 2) as u8, (x + y) as u8, 0]
            });
        }
    }
    Image {
        width: w,
        height: h,
        bgrx,
    }
}

fn close(a: &[u8], img: &Image, tol: i32) {
    for (i, (p, q)) in a.chunks_exact(3).zip(img.bgrx.chunks_exact(4)).enumerate() {
        for c in 0..3 {
            assert!(
                (p[c] as i32 - q[2 - c] as i32).abs() <= tol,
                "pixel {i} : {p:?} / {q:?}"
            );
        }
    }
}

fn read_png(d: &[u8]) -> (png::OutputInfo, Vec<u8>, Option<Vec<u8>>) {
    let mut r = png::Decoder::new(d).read_info().unwrap();
    let pal = r.info().palette.as_ref().map(|p| p.to_vec());
    let mut b = vec![0; r.output_buffer_size()];
    let i = r.next_frame(&mut b).unwrap();
    (i, b, pal)
}

#[test]
fn jpg() {
    let img = sample(61, 37);
    for quality in [85, 95] {
        let d = encode(&img, Format::Jpg { quality }).unwrap();
        let mut r = jpeg_decoder::Decoder::new(&d[..]);
        let px = r.decode().unwrap();
        let i = r.info().unwrap();
        assert_eq!((i.width, i.height), (61, 37));
        assert!(px[0] > 250 && px[1] > 250 && px[2] > 250, "le blanc reste blanc");
    }
}

#[test]
fn png_24_sans_perte() {
    let img = sample(61, 37);
    let (_, px, _) = read_png(&encode(&img, Format::Png { eight_bits: false }).unwrap());
    close(&px, &img, 0);
}

#[test]
fn png_8_bits() {
    let img = sample(200, 120);
    let (i, px, pal) = read_png(&encode(&img, Format::Png { eight_bits: true }).unwrap());
    assert_eq!(i.color_type, png::ColorType::Indexed);
    let pal = pal.unwrap();
    assert!(pal.len() <= 768);
    let rgb: Vec<u8> = px.iter().flat_map(|&p| pal[p as usize * 3..][..3].to_vec()).collect();
    assert_eq!(&rgb[..3], &[255, 255, 255]);
    close(&rgb, &img, 48);
}

#[test]
fn webp() {
    let d = encode(&sample(61, 37), Format::Webp { quality: 80 }).unwrap();
    let (mut w, mut h) = (0, 0);
    unsafe {
        let p = libwebp_sys::WebPDecodeRGB(d.as_ptr(), d.len(), &mut w, &mut h);
        assert!(!p.is_null() && *p > 250);
        libwebp_sys::WebPFree(p as _);
    }
    assert_eq!((w, h), (61, 37));
}

#[test]
fn trace_dans_tous_les_sens() {
    let want = Region {
        x: -10,
        y: 5,
        w: 31,
        h: 16,
    };
    for (a, b) in [
        ((-10, 5), (20, 20)),
        ((20, 20), (-10, 5)),
        ((20, 5), (-10, 20)),
        ((-10, 20), (20, 5)),
    ] {
        assert_eq!(Region::from_corners(a, b), want);
    }
}

#[test]
fn zone_et_ecrans() {
    // Écran secondaire à gauche : coordonnées négatives.
    let v = Region {
        x: -1920,
        y: -200,
        w: 4480,
        h: 1640,
    };
    let r = Region {
        x: -2000,
        y: 0,
        w: 100,
        h: 50,
    };
    assert_eq!(
        r.intersect(v),
        Some(Region {
            x: -1920,
            y: 0,
            w: 20,
            h: 50
        })
    );
    assert_eq!(Region { x: 5000, ..r }.intersect(v), None);
    let c = sample(10, 10)
        .crop(Region {
            x: 8,
            y: 9,
            w: 50,
            h: 50,
        })
        .unwrap();
    assert_eq!((c.width, c.height, c.bgrx.len()), (2, 1, 8));
}
