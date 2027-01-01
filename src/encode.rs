//! Compression JPG, PNG et WebP.
use crate::capture::Image;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Jpg { quality: u8 },
    Png { eight_bits: bool },
    Webp { quality: u8 },
}

impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Format::Jpg { .. } => "jpg",
            Format::Png { .. } => "png",
            Format::Webp { .. } => "webp",
        }
    }
}

pub fn encode(img: &Image, f: Format) -> Result<Vec<u8>, String> {
    match f {
        Format::Jpg { quality } => jpg(img, quality, quality < 90),
        Format::Png { eight_bits: true } => png8(img),
        Format::Png { eight_bits: false } => png24(img),
        Format::Webp { quality } => webp(img, quality),
    }
}

/// `subsample` : réduit la définition des couleurs (4:2:0), plus léger mais
/// moins net sur le texte coloré.
pub fn jpg(img: &Image, quality: u8, subsample: bool) -> Result<Vec<u8>, String> {
    use jpeg_encoder::*;
    let (w, h) = match (u16::try_from(img.width), u16::try_from(img.height)) {
        (Ok(w), Ok(h)) => (w, h),
        _ => return Err("Zone trop grande pour le format JPG.".into()),
    };
    let mut out = Vec::new();
    let mut e = Encoder::new(&mut out, quality.clamp(1, 100));
    e.set_sampling_factor(if subsample {
        SamplingFactor::F_2_2
    } else {
        SamplingFactor::F_1_1
    });
    e.set_optimized_huffman_tables(true);
    e.set_density(Density::Inch { x: 96, y: 96 });
    e.encode(&img.bgrx, w, h, ColorType::Bgra).map_err(|e| e.to_string())?;
    Ok(out)
}

fn rgb(img: &Image) -> impl Iterator<Item = [u8; 3]> + '_ {
    img.bgrx.chunks_exact(4).map(|p| [p[2], p[1], p[0]])
}

fn write_png(img: &Image, data: &[u8], palette: Option<Vec<u8>>) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, img.width, img.height);
    e.set_depth(png::BitDepth::Eight);
    e.set_compression(png::Compression::Default);
    e.set_pixel_dims(Some(png::PixelDimensions {
        xppu: 3780,
        yppu: 3780,
        unit: png::Unit::Meter,
    }));
    if let Some(p) = palette {
        e.set_color(png::ColorType::Indexed);
        e.set_palette(p);
        e.set_filter(png::FilterType::NoFilter);
    } else {
        e.set_color(png::ColorType::Rgb);
        e.set_adaptive_filter(png::AdaptiveFilterType::Adaptive);
    }
    let mut w = e.write_header().map_err(|e| e.to_string())?;
    w.write_image_data(data).map_err(|e| e.to_string())?;
    w.finish().map_err(|e| e.to_string())?;
    Ok(out)
}

fn png24(img: &Image) -> Result<Vec<u8>, String> {
    write_png(img, &rgb(img).flatten().collect::<Vec<u8>>(), None)
}

fn png8(img: &Image) -> Result<Vec<u8>, String> {
    let mut count: HashMap<[u8; 3], u32> = HashMap::new();
    for c in rgb(img) {
        *count.entry(c).or_default() += 1;
    }
    let mut colors: Vec<_> = count.into_iter().collect();
    colors.sort_unstable_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));

    let mut palette: Vec<[u8; 3]> = colors.iter().map(|c| c.0).collect();
    if palette.len() > 256 {
        // Les couleurs dominantes (fonds, texte) restent exactes : un fond blanc
        // doit rester blanc. Le reste de la palette est réparti par NeuQuant.
        palette.truncate(64);
        let rgba: Vec<u8> = rgb(img).flat_map(|[r, g, b]| [r, g, b, 255]).collect();
        let nq = color_quant::NeuQuant::new(10, 192, &rgba);
        palette.extend(nq.color_map_rgb().chunks_exact(3).map(|c| [c[0], c[1], c[2]]));
    }
    let nearest: HashMap<[u8; 3], u8> = colors
        .iter()
        .map(|(c, _)| {
            let dist = |p: &[u8; 3]| -> i32 { (0..3).map(|i| (p[i] as i32 - c[i] as i32).pow(2)).sum() };
            let i = (0..palette.len()).min_by_key(|&i| dist(&palette[i])).unwrap_or(0);
            (*c, i as u8)
        })
        .collect();
    let idx: Vec<u8> = rgb(img).map(|c| nearest[&c]).collect();
    write_png(img, &idx, Some(palette.concat()))
}

fn webp(img: &Image, quality: u8) -> Result<Vec<u8>, String> {
    let bgr: Vec<u8> = img.bgrx.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    unsafe {
        let mut p = std::ptr::null_mut();
        let n = libwebp_sys::WebPEncodeBGR(
            bgr.as_ptr(),
            img.width as i32,
            img.height as i32,
            img.width as i32 * 3,
            quality.clamp(1, 100) as f32,
            &mut p,
        );
        if n == 0 || p.is_null() {
            return Err("Échec de la compression WebP (16383 pixels maximum par côté).".into());
        }
        let v = std::slice::from_raw_parts(p, n).to_vec();
        libwebp_sys::WebPFree(p as _);
        Ok(v)
    }
}
