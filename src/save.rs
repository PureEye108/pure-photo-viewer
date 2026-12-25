//! Writes pictures: JPEG, PNG, WebP, TIFF, BMP, GIF and PDF. Also turns and crops JPEG files without loss.
use crate::{decode::{self, Pic}, meta};
use std::path::{Path, PathBuf};

pub const FORMATS: [&str; 7] = ["jpg", "png", "webp", "tif", "bmp", "gif", "pdf"];

fn flat(p: &Pic) -> Vec<u8> { // transparent places become white
    let mut v = Vec::with_capacity(p.w * p.h * 3);
    for c in p.px.chunks_exact(4) { if c[3] == 255 { v.extend_from_slice(&c[..3]); } else { let a = c[3] as u32; for i in 0..3 { v.push(((c[i] as u32 * a + 255 * (255 - a)) / 255) as u8); } } }
    v
}
pub fn jpeg(p: &Pic, quality: u8) -> Result<Vec<u8>, String> {
    let v = flat(p);
    let s = if quality >= 90 { turbojpeg::Subsamp::None } else { turbojpeg::Subsamp::Sub2x2 };
    let mut c = turbojpeg::Compressor::new().map_err(|e| e.to_string())?;
    c.set_quality(quality.clamp(1, 100) as i32).map_err(|e| e.to_string())?;
    c.set_subsamp(s).map_err(|e| e.to_string())?;
    c.set_optimize(true).map_err(|e| e.to_string())?;
    c.compress_to_vec(turbojpeg::Image { pixels: &v[..], width: p.w, pitch: p.w * 3, height: p.h, format: turbojpeg::PixelFormat::RGB }).map_err(|e| e.to_string())
}

/// EXIF for the new file: a copy from a JPEG original, or built from what is known about a RAW or HEIC file.
fn exif_for(from: &Path) -> Option<Vec<u8>> {
    let d = decode::map(from).ok()?;
    if d.starts_with(&[0xff, 0xd8]) { let mut e = meta::JpegParts::read(&d).exif?; meta::set_orientation(&mut e, 1); meta::drop_thumb(&mut e); return Some(e); }
    let i = meta::read(from);
    if i.model.is_empty() && i.taken == 0 { return None; }
    let d = meta::date_parts(i.taken); let date = format!("{:04}:{:02}:{:02} {:02}:{:02}:{:02}", d[0], d[1], d[2], d[3], d[4], d[5]);
    // (tag, kind, count, data): 2 text, 3 short, 4 long, 5 fraction
    type T = (u16, u16, u32, Vec<u8>);
    let txt = |t, s: &str| -> Option<T> { (!s.is_empty()).then(|| { let mut b = s.as_bytes().to_vec(); b.push(0); (t, 2, b.len() as u32, b) }) };
    let fr = |t, v: f32| -> Option<T> { (v > 0.0).then(|| { let (a, b) = if v < 0.3 { (1000, (1000.0 / v).round() as u32) } else { ((v * 100.0).round() as u32, 100) }; (t, 5, 1, [a.to_le_bytes(), b.to_le_bytes()].concat()) }) };
    let main: Vec<T> = [txt(0x10f, &i.make), txt(0x110, &i.model), Some((0x112, 3, 1, vec![1, 0])), (i.taken != 0).then(|| txt(0x132, &date)).flatten(), Some((0x8769, 4, 1, vec![0; 4]))].into_iter().flatten().collect();
    let sub: Vec<T> = [Some((0x9000, 7, 4, b"0232".to_vec())), Some((0xa001, 3, 1, vec![1, 0])), fr(0x829a, i.shutter), fr(0x829d, i.aperture), (i.iso > 0).then(|| (0x8827, 3, 1, (i.iso.min(65535) as u16).to_le_bytes().to_vec())), (i.taken != 0).then(|| txt(0x9003, &date)).flatten(), fr(0x920a, i.focal), txt(0xa434, &i.lens)].into_iter().flatten().collect();
    let mut sub = sub; sub.sort_by_key(|x| x.0); // the standard wants rising numbers
    let mut o = b"II*\0\x08\0\0\0".to_vec();
    let dir = |o: &mut Vec<u8>, v: &[T], sub_at: Option<u32>| {
        let start = o.len(); let mut data = start + 2 + v.len() * 12 + 4; let mut extra = vec![];
        o.extend((v.len() as u16).to_le_bytes());
        for (t, k, n, b) in v { o.extend(t.to_le_bytes()); o.extend(k.to_le_bytes()); o.extend(n.to_le_bytes()); if let (0x8769, Some(s)) = (*t, sub_at) { o.extend(s.to_le_bytes()); } else if b.len() <= 4 { let mut c = b.clone(); c.resize(4, 0); o.extend(c); } else { o.extend((data as u32).to_le_bytes()); extra.extend(b); data += b.len(); if b.len() % 2 == 1 { extra.push(0); data += 1; } } }
        o.extend([0; 4]); o.extend(extra);
    };
    let mut probe = o.clone(); dir(&mut probe, &main, Some(0));
    dir(&mut o, &main, Some(probe.len() as u32)); dir(&mut o, &sub, None);
    Some(o)
}

#[derive(Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct SaveOpt { pub format: String, pub quality: u8, pub keep_info: bool }
impl Default for SaveOpt { fn default() -> Self { SaveOpt { format: "jpg".into(), quality: 92, keep_info: true } } }

pub fn encode(p: &Pic, o: &SaveOpt, from: Option<&Path>) -> Result<Vec<u8>, String> {
    use image::{codecs, ExtendedColorType as C, ImageEncoder};
    let e = |x: image::ImageError| x.to_string();
    let (w, h) = (p.w as u32, p.h as u32);
    let opaque = p.px.iter().skip(3).step_by(4).all(|a| *a == 255);
    let mut b = std::io::Cursor::new(vec![]);
    match o.format.as_str() {
        "jpg" | "jpeg" => {
            let j = jpeg(p, o.quality)?;
            let from = from.filter(|_| o.keep_info);
            let exif = from.and_then(exif_for);
            let i = from.map(meta::read).unwrap_or_default();
            let j = meta::edit_jpeg(&j, &meta::JpegEdit { exif: exif.map(Some), icc: Some(Some(moxcms::ColorProfile::new_srgb().encode().map_err(|_| "colour profile")?)), ..Default::default() })?;
            return Ok(if i.rating != 0 || i.label != 0 { meta::with_rating(&j, i.rating, i.label)? } else { j });
        }
        "png" => { let c = codecs::png::PngEncoder::new_with_quality(&mut b, codecs::png::CompressionType::Default, codecs::png::FilterType::Adaptive); if opaque { c.write_image(&flat(p), w, h, C::Rgb8).map_err(e)? } else { c.write_image(&p.px, w, h, C::Rgba8).map_err(e)? } }
        "webp" => { if p.w > 16383 || p.h > 16383 { return Err("WebP allows at most 16383 pixels".into()); } let q = webp::Encoder::from_rgba(&p.px, w, h); return Ok(if o.quality >= 100 { q.encode_lossless() } else { q.encode(o.quality as f32) }.to_vec()); }
        "tif" | "tiff" => { let c = codecs::tiff::TiffEncoder::new(&mut b); if opaque { c.write_image(&flat(p), w, h, C::Rgb8).map_err(e)? } else { c.write_image(&p.px, w, h, C::Rgba8).map_err(e)? } }
        "bmp" => codecs::bmp::BmpEncoder::new(&mut b).write_image(&flat(p), w, h, C::Rgb8).map_err(e)?,
        "gif" => codecs::gif::GifEncoder::new_with_speed(&mut b, 8).encode(&p.px, w, h, C::Rgba8).map_err(e)?,
        "pdf" => return pdf(&[(jpeg(p, o.quality)?, p.w, p.h)], None),
        x => return Err(format!("cannot write .{x}")),
    }
    Ok(b.into_inner())
}
pub fn write(p: &Pic, to: &Path, o: &SaveOpt, from: Option<&Path>) -> Result<(), String> { meta::replace_file(to, &encode(p, o, from)?, false) }

/// A PDF with one JPEG picture on each page. Without a page size every page is as large as its picture.
pub fn pdf(pages: &[(Vec<u8>, usize, usize)], paper: Option<(f32, f32, f32)>) -> Result<Vec<u8>, String> {
    let mut o = b"%PDF-1.5\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut at = vec![];
    let obj = |o: &mut Vec<u8>, at: &mut Vec<usize>, head: String, data: Option<&[u8]>| { at.push(o.len()); o.extend(format!("{} 0 obj\n{head}\n", at.len()).bytes()); if let Some(d) = data { o.extend(b"stream\n"); o.extend(d); o.extend(b"\nendstream\n"); } o.extend(b"endobj\n"); };
    let kids: String = (0..pages.len()).map(|i| format!("{} 0 R ", 3 + i * 3)).collect();
    obj(&mut o, &mut at, "<</Type/Catalog/Pages 2 0 R>>".into(), None);
    obj(&mut o, &mut at, format!("<</Type/Pages/Kids[{kids}]/Count {}>>", pages.len()), None);
    for (i, (j, w, h)) in pages.iter().enumerate() {
        let (w, h) = (*w as f32, *h as f32);
        let (pw, ph, iw, ih) = match paper { Some((a, b, m)) => { let (a, b) = if (w > h) != (a > b) { (b, a) } else { (a, b) }; let k = ((a - 2.0 * m) / w).min((b - 2.0 * m) / h); (a, b, w * k, h * k) } None => { let k = 842.0 / w.max(h); (w * k, h * k, w * k, h * k) } };
        obj(&mut o, &mut at, format!("<</Type/Page/Parent 2 0 R/MediaBox[0 0 {pw:.2} {ph:.2}]/Contents {} 0 R/Resources<</XObject<</I {} 0 R>>>>>>", 4 + i * 3, 5 + i * 3), None);
        let c = format!("q {iw:.2} 0 0 {ih:.2} {:.2} {:.2} cm /I Do Q", (pw - iw) / 2.0, (ph - ih) / 2.0);
        obj(&mut o, &mut at, format!("<</Length {}>>", c.len()), Some(c.as_bytes()));
        obj(&mut o, &mut at, format!("<</Type/XObject/Subtype/Image/Width {w}/Height {h}/ColorSpace/DeviceRGB/BitsPerComponent 8/Filter/DCTDecode/Length {}>>", j.len()), Some(j));
    }
    let x = o.len();
    o.extend(format!("xref\n0 {}\n0000000000 65535 f \n", at.len() + 1).bytes());
    for a in &at { o.extend(format!("{a:010} 00000 n \n").bytes()); }
    o.extend(format!("trailer\n<</Size {}/Root 1 0 R>>\nstartxref\n{x}\n%%EOF\n", at.len() + 1).bytes());
    Ok(o)
}

/// Turns a file on the disk without any loss. JPEG only. `o` is the turn as an EXIF orientation number (6 right, 8 left, 3 half, 2 and 4 mirror).
pub fn turn_file(p: &Path, o: u8) -> Result<(), String> {
    if !decode::is_jpeg(p) { return Err("only JPEG files can be turned without loss".into()); }
    let d = std::fs::read(p).map_err(|e| e.to_string())?;
    let now = meta::JpegParts::read(&d).exif.as_deref().map(meta::orientation).unwrap_or(1);
    let all = combine(now, o);
    use turbojpeg::{Transform, TransformOp as T};
    let op = match all { 2 => T::Hflip, 3 => T::Rot180, 4 => T::Vflip, 5 => T::Transpose, 6 => T::Rot90, 7 => T::Transverse, 8 => T::Rot270, _ => T::None };
    let mut t = Transform::op(op); t.perfect = true; t.optimize = true;
    let fix = |j: &[u8], o: u8| { let mut e = meta::JpegParts::read(j).exif.unwrap_or_else(|| meta::small_exif(o)); if !meta::set_orientation(&mut e, o) { e = meta::small_exif(o); } if o == 1 { meta::drop_thumb(&mut e); } meta::edit_jpeg(j, &meta::JpegEdit { exif: Some(Some(e)), ..Default::default() }) };
    // if the size does not allow an exact turn of the blocks, only the "which way is up" mark is changed; also without loss
    let j = match turbojpeg::transform(&t, &d) { Ok(j) => fix(&j, 1)?, Err(_) => fix(&d, all)? };
    meta::replace_file(p, &j, true)
}
/// First `a`, then `b`, as one orientation number.
pub fn combine(a: u8, b: u8) -> u8 {
    let p = |o: u8| Pic { w: 3, h: 2, px: (0..24).collect() }.oriented(o);
    let want = p(a).oriented(b);
    (1..=8).find(|o| { let q = p(*o); q.w == want.w && q.px == want.px }).unwrap_or(1)
}
/// Crops a JPEG file without loss, to the nearest block edge. Coordinates are for the upright picture.
pub fn crop_jpeg(p: &Path, x: usize, y: usize, w: usize, h: usize) -> Result<Vec<u8>, String> {
    let d = std::fs::read(p).map_err(|e| e.to_string())?;
    let e = |x: turbojpeg::Error| x.to_string();
    let hd = turbojpeg::read_header(&d).map_err(e)?;
    let o = meta::JpegParts::read(&d).exif.as_deref().map(meta::orientation).unwrap_or(1);
    let (sw, sh) = (hd.width, hd.height);
    let (x, y, w, h) = match o { 2 => (sw - x - w, y, w, h), 3 => (sw - x - w, sh - y - h, w, h), 4 => (x, sh - y - h, w, h), 5 => (y, x, h, w), 6 => (y, sh - x - w, h, w), 7 => (sw - y - h, sh - x - w, h, w), 8 => (sw - y - h, x, h, w), _ => (x, y, w, h) };
    let (mw, mh) = hd.subsamp.mcu_size();
    let (x0, y0) = (x / mw * mw, y / mh * mh);
    let mut t = turbojpeg::Transform::default();
    t.crop = Some(turbojpeg::TransformCrop { x: x0, y: y0, width: Some((w + x - x0).min(sw - x0)), height: Some((h + y - y0).min(sh - y0)) });
    t.optimize = true;
    Ok(turbojpeg::transform(&t, &d).map_err(e)?.to_vec())
}

/// A name that is not used yet: "a.jpg", "a (2).jpg", ...
pub fn free_name(p: &Path) -> PathBuf {
    if !p.exists() { return p.to_path_buf(); }
    let (s, e) = (p.file_stem().unwrap_or_default().to_string_lossy().into_owned(), p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default());
    (2..).map(|i| p.with_file_name(format!("{s} ({i}){e}"))).find(|q| !q.exists()).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn turns_add_up() { assert_eq!(combine(6, 8), 1); assert_eq!(combine(6, 6), 3); assert_eq!(combine(1, 6), 6); assert_eq!(combine(2, 2), 1); assert_eq!(combine(8, 6), 1); }
    #[test]
    fn lossless_turning() {
        for (w, h) in [(64, 48), (61, 47)] {
            let p = Pic { w, h, px: (0..w * h).flat_map(|i| [(i % w * 3) as u8, (i / w * 4) as u8, 80, 255]).collect() };
            let f = std::env::temp_dir().join(format!("ppv-turn-{}-{w}.jpg", std::process::id()));
            std::fs::write(&f, jpeg(&p, 95).unwrap()).unwrap();
            let a = decode::open(&f, 0, false).unwrap().pic;
            turn_file(&f, 6).unwrap();
            let b = decode::open(&f, 0, false).unwrap().pic;
            assert_eq!((b.w, b.h), (h, w));
            let c = a.clone().oriented(6);
            assert!(b.px.iter().zip(&c.px).all(|(x, y)| x.abs_diff(*y) <= 12), "{w}");
            for _ in 0..3 { turn_file(&f, 6).unwrap(); }
            assert!(decode::open(&f, 0, false).unwrap().pic.px == a.px, "four turns {w}");
            std::fs::write(&f, crop_jpeg(&f, 16, 16, 32, 16).unwrap()).unwrap();
            let c = decode::open(&f, 0, false).unwrap().pic; assert_eq!((c.w, c.h), (32, 16)); assert_eq!(c.at(3, 3), a.at(19, 19));
            std::fs::remove_file(f).unwrap();
        }
    }
    #[test]
    fn every_format_opens_again() {
        let p = Pic { w: 50, h: 40, px: (0..2000).flat_map(|i| [(i % 50 * 5) as u8, (i / 50 * 6) as u8, 80, 255]).collect() };
        for f in FORMATS { let d = encode(&p, &SaveOpt { format: f.into(), quality: 95, keep_info: true }, None).unwrap(); if f == "pdf" { assert!(d.starts_with(b"%PDF") && d.ends_with(b"%%EOF\n")); continue; } let s = decode::open_bytes(&d, f, 0, false).unwrap(); assert_eq!((s.pic.w, s.pic.h), (50, 40), "{f}"); let e = s.pic.px.iter().zip(&p.px).map(|(a, b)| a.abs_diff(*b) as u32).sum::<u32>() / 8000; assert!(e < if f == "gif" { 14 } else { 6 }, "{f} {e}"); }
    }
}
