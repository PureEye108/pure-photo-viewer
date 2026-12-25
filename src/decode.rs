//! Opens every picture format and returns upright sRGB pixels, at the size that is needed.
use crate::{meta, raw};
use std::{fs::File, path::Path};

pub const RAW: &[&str] = &["nef", "nrw", "cr2", "cr3", "crw", "arw", "sr2", "srf", "raf", "rw2", "rwl", "orf", "pef", "dng", "srw", "x3f", "3fr", "fff", "iiq", "erf", "kdc", "dcr", "mrw", "mef", "mos", "gpr", "raw"];
pub const PLAIN: &[&str] = &["jpg", "jpeg", "jpe", "jfif", "png", "apng", "gif", "webp", "tif", "tiff", "bmp", "dib", "ico", "cur", "tga", "ppm", "pgm", "pbm", "pnm", "hdr", "exr", "qoi", "dds", "heic", "heif", "hif", "avif", "jxl", "svg", "svgz", "psd"];

pub fn ext(p: &Path) -> String { p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() }
pub fn is_raw(p: &Path) -> bool { RAW.contains(&ext(p).as_str()) }
pub fn is_jpeg(p: &Path) -> bool { matches!(ext(p).as_str(), "jpg" | "jpeg" | "jpe" | "jfif") }
pub fn is_picture(p: &Path) -> bool { let e = ext(p); PLAIN.contains(&e.as_str()) || RAW.contains(&e.as_str()) }

/// RGBA pixels, 8 bits, sRGB, upright.
#[derive(Clone, Default)]
pub struct Pic { pub w: usize, pub h: usize, pub px: Vec<u8> }

impl Pic {
    pub fn new(w: usize, h: usize, c: [u8; 4]) -> Pic { Pic { w, h, px: c.iter().copied().cycle().take(w * h * 4).collect() } }
    pub fn from_rgb(w: usize, h: usize, rgb: &[u8]) -> Pic {
        let mut px = vec![255u8; w * h * 4];
        for (d, s) in px.chunks_exact_mut(4).zip(rgb.chunks_exact(3)) { d[..3].copy_from_slice(s); }
        Pic { w, h, px }
    }
    pub fn at(&self, x: usize, y: usize) -> [u8; 4] { let i = (y * self.w + x) * 4; [self.px[i], self.px[i + 1], self.px[i + 2], self.px[i + 3]] }
    /// Turns the picture upright. `o` is the EXIF orientation number, 1 to 8.
    pub fn oriented(self, o: u8) -> Pic {
        if !(2..=8).contains(&o) { return self; }
        let (w, h) = (self.w, self.h);
        let (nw, nh) = if o >= 5 { (h, w) } else { (w, h) };
        let mut px = vec![0u8; self.px.len()];
        let src = &self.px;
        use rayon::prelude::*;
        px.par_chunks_exact_mut(nw * 4).enumerate().for_each(|(y, row)| for x in 0..nw {
            let (sx, sy) = match o { 2 => (w - 1 - x, y), 3 => (w - 1 - x, h - 1 - y), 4 => (x, h - 1 - y), 5 => (y, x), 6 => (y, h - 1 - x), 7 => (w - 1 - y, h - 1 - x), _ => (w - 1 - y, x) };
            let i = (sy * w + sx) * 4;
            row[x * 4..x * 4 + 4].copy_from_slice(&src[i..i + 4]);
        });
        Pic { w: nw, h: nh, px }
    }
    /// High quality resize (Lanczos).
    pub fn resized(&self, w: usize, h: usize) -> Pic { self.resized_with(w, h, fast_image_resize::FilterType::Lanczos3) }
    pub fn resized_with(&self, w: usize, h: usize, f: fast_image_resize::FilterType) -> Pic {
        use fast_image_resize::{images::{Image, ImageRef}, PixelType, ResizeAlg, ResizeOptions, Resizer};
        let (w, h) = (w.max(1), h.max(1));
        if (w, h) == (self.w, self.h) { return self.clone(); }
        let Ok(s) = ImageRef::new(self.w as u32, self.h as u32, &self.px, PixelType::U8x4) else { return self.clone() };
        let mut d = Image::new(w as u32, h as u32, PixelType::U8x4);
        let opaque = self.px.iter().skip(3).step_by(4 * 97).all(|a| *a == 255) && self.px.iter().skip(3).step_by(4).all(|a| *a == 255);
        let _ = Resizer::new().resize(&s, &mut d, &ResizeOptions::new().resize_alg(ResizeAlg::Convolution(f)).use_alpha(!opaque));
        Pic { w, h, px: d.into_vec() }
    }
    /// Size that fits into a box without growing.
    pub fn fit(&self, bw: usize, bh: usize) -> (usize, usize) { fit(self.w, self.h, bw, bh) }
}

pub fn fit(w: usize, h: usize, bw: usize, bh: usize) -> (usize, usize) {
    let k = (bw as f64 / w.max(1) as f64).min(bh as f64 / h.max(1) as f64).min(1.0);
    (((w as f64 * k).round() as usize).max(1), ((h as f64 * k).round() as usize).max(1))
}

/// A decoded picture. `full` is the size of the original, `pic` may be smaller when less was asked for.
pub struct Shot { pub pic: Pic, pub full: (usize, usize), pub frames: Vec<(Pic, u32)>, pub developed: bool }

fn shot(pic: Pic) -> Shot { let full = (pic.w, pic.h); Shot { pic, full, frames: vec![], developed: false } }

/// Safety limit: 400 megapixels.
const MAX_PIXELS: usize = 400_000_000;

pub struct Map(Option<memmap2::Mmap>);
impl std::ops::Deref for Map { type Target = [u8]; fn deref(&self) -> &[u8] { self.0.as_deref().unwrap_or(&[]) } }
pub fn map(p: &Path) -> Result<Map, String> {
    let f = File::open(p).map_err(|e| e.to_string())?;
    if f.metadata().map_err(|e| e.to_string())?.len() == 0 { return Err("the file is empty".into()); }
    // SAFETY: the bytes are only read; decoders check every length themselves.
    Ok(Map(Some(unsafe { memmap2::Mmap::map(&f) }.map_err(|e| e.to_string())?)))
}

/// Opens a picture so that its long side is at least `want` pixels (0 = full size).
/// `develop` uses the sensor data of RAW files instead of the camera's preview.
pub fn open(p: &Path, want: usize, develop: bool) -> Result<Shot, String> {
    let d = map(p)?;
    // a broken file must never close the viewer
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| open_bytes(&d, &ext(p), want, develop))).unwrap_or_else(|_| Err("the file is damaged".into()))
}

pub fn open_bytes(d: &[u8], ext: &str, want: usize, develop: bool) -> Result<Shot, String> {
    // go by the content first, the name can be wrong
    if d.starts_with(&[0xff, 0xd8]) { return jpeg(d, want, None); }
    if d.len() > 12 && &d[4..8] == b"ftyp" && &d[8..11] != b"crx" { return heif(d, want); }
    if d.starts_with(&[0xff, 0x0a]) || d.starts_with(&[0, 0, 0, 0x0c, b'J', b'X', b'L', b' ']) { return jxl(d); }
    if d.starts_with(b"8BPS") { return psd(d); }
    if RAW.contains(&ext) {
        match raw_file(d, want, develop) { Ok(s) => return Ok(s), Err(e) => return image_crate(d, ext).or_else(|_| rescue(d, want)).map_err(|_| e) }
    }
    if ext == "svg" || ext == "svgz" { return svg(d, want); }
    image_crate(d, ext)
}

/// Last help for a damaged RAW file: the largest JPEG picture anywhere inside.
fn rescue(d: &[u8], want: usize) -> Result<Shot, String> {
    let mut best = (0, 0);
    let mut i = 0;
    while let Some(k) = memchr3(&d[i..]) {
        let a = i + k; i = a + 3;
        if let Ok(h) = turbojpeg::read_header(&d[a..]) { let n = h.width * h.height; if n > best.0 && n >= 160 * 120 { best = (n, a); } }
    }
    if best.0 == 0 { return Err("nothing found".into()); }
    jpeg(&d[best.1..], want, None)
}
fn memchr3(d: &[u8]) -> Option<usize> { d.windows(3).position(|w| w == [0xff, 0xd8, 0xff]) }

fn raw_file(d: &[u8], want: usize, develop: bool) -> Result<Shot, String> {
    let r = raw::Raw::open(d)?;
    let i = r.info();
    let o = i.orientation();
    let full = if o >= 5 { (i.height as usize, i.width as usize) } else { (i.width as usize, i.height as usize) };
    let preview = |want: usize| -> Result<Pic, String> {
        Ok(match r.preview(if want == 0 { u32::MAX >> 1 } else { want as u32 })? {
            raw::Preview::Jpeg(j) => jpeg(&j, want, Some(o))?.pic,
            raw::Preview::Rgb(w, h, v) => Pic::from_rgb(w, h, &v).oriented(o),
        })
    };
    if develop {
        let small = preview(400).ok();
        match r.develop(want > 0 && want * 2 <= full.0.max(full.1)) {
            Ok((w, h, v)) => { let mut pic = Pic::from_rgb(w, h, &v); if let Some(s) = small { match_tone(&mut pic, &s); } return Ok(Shot { pic, full, frames: vec![], developed: true }); }
            Err(e) => { if small.is_none() { return Err(e); } return raw_file(d, want, false); }
        }
    }
    match preview(want) {
        // some cameras store only a tiny preview: develop those
        Ok(pic) if pic.w.max(pic.h) >= want.min(1000) && (want > 0 || pic.w.max(pic.h) >= 1000) => { let f = if want == 0 { (pic.w, pic.h) } else { full }; Ok(Shot { pic, full: f, frames: vec![], developed: false }) }
        other => match r.develop(want > 0 && want * 2 <= full.0.max(full.1)) {
            Ok((w, h, v)) => { let mut pic = Pic::from_rgb(w, h, &v); if let Ok(s) = &other { match_tone(&mut pic, s); } Ok(Shot { pic, full, frames: vec![], developed: true }) }
            Err(e) => other.map(shot).map_err(|_| e),
        },
    }
}

/// Gives a developed RAW the brightness and contrast of the camera's own picture, with one smooth curve.
fn match_tone(p: &mut Pic, cam: &Pic) {
    let hist = |q: &Pic| { let mut h = [0f64; 256]; let step = (q.w * q.h / 200_000).max(1); let mut n = 0.0; for c in q.px.chunks_exact(4).step_by(step) { h[luma(c) as usize] += 1.0; n += 1.0; } let mut s = 0.0; for v in h.iter_mut() { s += *v / n; *v = s; } h };
    let (a, b) = (hist(p), hist(cam));
    let mut m = [0f64; 256];
    let mut j = 0;
    for i in 0..256 { while j < 255 && b[j] < a[i] { j += 1; } m[i] = j as f64; }
    // smooth it, and keep it rising from black to white
    for _ in 0..3 { let q = m; for i in 0..256usize { let (l, r) = (i.saturating_sub(8), (i + 8).min(255)); m[i] = q[l..=r].iter().sum::<f64>() / (r - l + 1) as f64; } }
    let (lo, hi) = (m[0], m[255].max(m[0] + 1.0));
    let mut t = [0u8; 256];
    let mut last = 0.0f64;
    for i in 0..256 { let v = if hi - lo < 40.0 { i as f64 } else { m[i] - lo * (1.0 - i as f64 / 255.0) }; last = last.max(v); t[i] = last.clamp(0.0, 255.0) as u8; }
    use rayon::prelude::*;
    p.px.par_chunks_exact_mut(4 * 4096).for_each(|c| for q in c.chunks_exact_mut(4) { for k in &mut q[..3] { *k = t[*k as usize]; } });
    let n = p.px.len() / (4 * 4096) * 4 * 4096;
    for q in p.px[n..].chunks_exact_mut(4) { for k in &mut q[..3] { *k = t[*k as usize]; } }
}
pub fn luma(c: &[u8]) -> u8 { ((c[0] as u32 * 54 + c[1] as u32 * 183 + c[2] as u32 * 19) >> 8) as u8 }

/// JPEG, decoded straight to a smaller size when that is enough.
fn jpeg(d: &[u8], want: usize, orientation: Option<u8>) -> Result<Shot, String> {
    let s = |e: turbojpeg::Error| e.to_string();
    let mut t = turbojpeg::Decompressor::new().map_err(s)?;
    t.set_accept_warnings(true); // show what is left of damaged files
    let h = t.read_header(d).map_err(s)?;
    if h.width * h.height > MAX_PIXELS { return Err("the picture is too large".into()); }
    let mut k = 8;
    if want > 0 { for n in [1, 2, 4] { if (h.width.max(h.height) * n).div_ceil(8) >= want { k = n; break; } } }
    let f = turbojpeg::ScalingFactor::new(k, 8);
    if k < 8 { t.set_scaling_factor(f).map_err(s)?; }
    let (w, ht) = (f.scale(h.width), f.scale(h.height));
    let cmyk = matches!(h.colorspace, turbojpeg::Colorspace::CMYK | turbojpeg::Colorspace::YCCK);
    let mut px = vec![255u8; w * ht * 4];
    let format = if cmyk { turbojpeg::PixelFormat::CMYK } else { turbojpeg::PixelFormat::RGBA };
    t.decompress(d, turbojpeg::Image { pixels: &mut px[..], width: w, pitch: w * 4, height: ht, format }).map_err(s)?;
    if cmyk { for c in px.chunks_exact_mut(4) { let k = c[3] as u32; for i in 0..3 { c[i] = (c[i] as u32 * k / 255) as u8; } c[3] = 255; } }
    let seg = meta::JpegParts::read(d);
    if !cmyk { if let Some(icc) = &seg.icc { to_srgb(&mut px, icc); } }
    let o = orientation.unwrap_or_else(|| seg.exif.as_deref().map(meta::orientation).unwrap_or(1));
    let full = if o >= 5 { (h.height, h.width) } else { (h.width, h.height) };
    Ok(Shot { pic: Pic { w, h: ht, px }.oriented(o), full, frames: vec![], developed: false })
}

/// Converts pixels from the picture's own colour profile to sRGB.
pub fn to_srgb(px: &mut [u8], icc: &[u8]) {
    use moxcms::{ColorProfile, DataColorSpace, Layout, TransformOptions};
    let Ok(src) = ColorProfile::new_from_slice(icc) else { return };
    if src.color_space != DataColorSpace::Rgb { return; }
    // plain sRGB needs no work
    let has = |s: &[u8]| icc.windows(s.len()).take(4000).any(|w| w == s);
    if icc.len() < 4000 && (has(b"sRGB IEC61966") || has(b"s\0R\0G\0B\0 \0I\0E\0C")) { return; }
    let Ok(t) = src.create_transform_8bit(Layout::Rgba, &ColorProfile::new_srgb(), Layout::Rgba, TransformOptions::default()) else { return };
    use rayon::prelude::*;
    px.par_chunks_mut(4 * 65536).for_each(|c| { let s = c.to_vec(); let _ = t.transform(&s, c); });
}

fn heif(d: &[u8], want: usize) -> Result<Shot, String> {
    let o = heifer::Options::default();
    if want > 0 {
        if let Ok(Some(t)) = heifer::decode_thumbnail_srgb_rgba8(d, &o) {
            if t.width.max(t.height) as usize >= want {
                if let Ok(i) = heifer::read_info(d) { return Ok(Shot { full: (i.width as usize, i.height as usize), ..shot(Pic { w: t.width as usize, h: t.height as usize, px: t.data }) }); }
            }
        }
    }
    let i = heifer::decode_srgb_rgba8(d, &o).map_err(|e| e.to_string())?;
    Ok(shot(Pic { w: i.width as usize, h: i.height as usize, px: i.data }))
}

fn jxl(d: &[u8]) -> Result<Shot, String> {
    let mut i = jxl_oxide::JxlImage::builder().read(std::io::Cursor::new(d)).map_err(|e| e.to_string())?;
    i.request_color_encoding(jxl_oxide::EnumColourEncoding::srgb(jxl_oxide::RenderingIntent::Relative));
    let r = i.render_frame(0).map_err(|e| e.to_string())?;
    let mut s = r.stream();
    let (w, h, n) = (s.width() as usize, s.height() as usize, s.channels() as usize);
    let mut b = vec![0u8; w * h * n];
    s.write_to_buffer(&mut b);
    let mut p = Pic::new(w, h, [255; 4]);
    for (q, c) in p.px.chunks_exact_mut(4).zip(b.chunks_exact(n)) { match n { 1 | 2 => { q[..3].fill(c[0]); if n == 2 { q[3] = c[1]; } } _ => { q[..3].copy_from_slice(&c[..3]); if n > 3 { q[3] = c[3]; } } } }
    Ok(shot(p))
}

fn psd(d: &[u8]) -> Result<Shot, String> {
    let p = psd::Psd::from_bytes(d).map_err(|e| e.to_string())?;
    let mut q = Pic { w: p.width() as usize, h: p.height() as usize, px: p.rgba() };
    if q.px.chunks_exact(4).all(|c| c[3] == 0) { for c in q.px.chunks_exact_mut(4) { c[3] = 255; } }
    Ok(shot(q))
}

fn svg(d: &[u8], want: usize) -> Result<Shot, String> {
    use resvg::{tiny_skia, usvg};
    static FONTS: std::sync::OnceLock<std::sync::Arc<usvg::fontdb::Database>> = std::sync::OnceLock::new();
    let fonts = FONTS.get_or_init(|| { let mut f = usvg::fontdb::Database::new(); f.load_system_fonts(); std::sync::Arc::new(f) });
    let o = usvg::Options { fontdb: fonts.clone(), ..Default::default() };
    let t = usvg::Tree::from_data(d, &o).map_err(|e| e.to_string())?;
    let s = t.size();
    let long = s.width().max(s.height());
    let k = (want.max(1600) as f32 / long).min(8.0).max(0.01);
    let (w, h) = (((s.width() * k) as u32).max(1), ((s.height() * k) as u32).max(1));
    let mut m = tiny_skia::Pixmap::new(w, h).ok_or("the drawing is too large")?;
    resvg::render(&t, tiny_skia::Transform::from_scale(k, k), &mut m.as_mut());
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for c in m.pixels() { let c = c.demultiply(); px.extend([c.red(), c.green(), c.blue(), c.alpha()]); }
    Ok(shot(Pic { w: w as usize, h: h as usize, px }))
}

fn image_crate(d: &[u8], ext: &str) -> Result<Shot, String> {
    use image::{AnimationDecoder, ImageDecoder, ImageFormat, ImageReader};
    let s = |e: image::ImageError| e.to_string();
    let c = || std::io::Cursor::new(d);
    let f = image::guess_format(d).ok().or_else(|| ImageFormat::from_extension(ext).filter(|f| *f != ImageFormat::Jpeg)).ok_or("this is not a picture, or its kind is not supported")?;
    if f == ImageFormat::Ico { // big icons are PNG files inside
        let sig = b"\x89PNG\r\n\x1a\n"; let best = (0..d.len().saturating_sub(24)).filter(|i| d[*i..].starts_with(sig)).max_by_key(|i| u32::from_be_bytes(d[i + 16..i + 20].try_into().unwrap()));
        if let Some(i) = best { return image_crate(&d[i..], "png"); }
    }
    // moving pictures
    let frames = |i: image::Frames| -> Vec<(Pic, u32)> {
        let mut v = vec![]; let mut bytes = 0;
        for f in i { let Ok(f) = f else { break }; let (n, q) = f.delay().numer_denom_ms(); let b = f.into_buffer(); bytes += b.len(); v.push((Pic { w: b.width() as usize, h: b.height() as usize, px: b.into_raw() }, (n / q.max(1)).max(20))); if bytes > 1_200_000_000 { break; } }
        v
    };
    let moving = match f {
        ImageFormat::Gif => image::codecs::gif::GifDecoder::new(c()).map(|x| frames(x.into_frames())).unwrap_or_default(),
        ImageFormat::WebP => image::codecs::webp::WebPDecoder::new(c()).ok().filter(|x| x.has_animation()).map(|x| frames(x.into_frames())).unwrap_or_default(),
        ImageFormat::Png => image::codecs::png::PngDecoder::new(c()).ok().filter(|x| x.is_apng().unwrap_or(false)).and_then(|x| x.apng().ok()).map(|x| frames(x.into_frames())).unwrap_or_default(),
        _ => vec![],
    };
    if moving.len() > 1 { let pic = moving[0].0.clone(); return Ok(Shot { full: (pic.w, pic.h), pic, frames: moving, developed: false }); }
    let mut r = ImageReader::with_format(c(), f);
    let mut l = image::Limits::default(); l.max_alloc = Some(4_000_000_000); r.limits(l);
    let mut dec = r.into_decoder().map_err(s)?;
    let (w, h) = dec.dimensions();
    if w as usize * h as usize > MAX_PIXELS { return Err("the picture is too large".into()); }
    let icc = dec.icc_profile().ok().flatten();
    let o = dec.orientation().map(|o| o.to_exif()).unwrap_or(1);
    let img = image::DynamicImage::from_decoder(dec).map_err(s)?;
    let img = if matches!(f, ImageFormat::Hdr | ImageFormat::OpenExr) { tone_map(img) } else { img.into_rgba8() };
    let mut p = Pic { w: w as usize, h: h as usize, px: img.into_raw() };
    if let Some(i) = icc { to_srgb(&mut p.px, &i); }
    Ok(shot(p.oriented(o)))
}

/// Light values above white are rolled off gently.
fn tone_map(i: image::DynamicImage) -> image::RgbaImage {
    let f = i.into_rgba32f();
    image::RgbaImage::from_fn(f.width(), f.height(), |x, y| {
        let p = f.get_pixel(x, y).0;
        let g = |v: f32| { let v = v.max(0.0); let v = v * (1.0 + v / 16.0) / (1.0 + v) * 1.4; (if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }).clamp(0.0, 1.0) * 255.0 };
        image::Rgba([g(p[0]) as u8, g(p[1]) as u8, g(p[2]) as u8, (p[3].clamp(0.0, 1.0) * 255.0) as u8])
    })
}

/// A small picture for the thumbnail view, at most `size` pixels on the long side. Also gives the full size.
pub fn thumbnail(p: &Path, size: usize) -> Result<(Pic, (usize, usize)), String> {
    let s = open(p, size, false)?;
    let (w, h) = s.pic.fit(size, size);
    Ok((s.pic.resized_with(w, h, fast_image_resize::FilterType::CatmullRom), s.full))
}
