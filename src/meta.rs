//! Reads and writes information in files: EXIF, star ratings, colour labels, comments, sizes of JPEG parts.
//! Ratings follow the XMP standard, so Lightroom, Bridge, Capture One and digiKam see the same stars.
use crate::{decode, raw};
use std::path::{Path, PathBuf};

const XMP_HEAD: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";

/// The marker segments of a JPEG file.
#[derive(Default)]
pub struct JpegParts { pub exif: Option<Vec<u8>>, pub icc: Option<Vec<u8>>, pub xmp: Option<String>, pub comment: Option<String>, /// start and end of every segment before the picture data, with its marker
    pub segs: Vec<(u8, usize, usize)>, pub data: usize }

impl JpegParts {
    pub fn read(d: &[u8]) -> JpegParts {
        let mut o = JpegParts::default();
        let (mut i, mut icc) = (2, vec![]);
        while i + 4 <= d.len() && d[i] == 0xff {
            let m = d[i + 1];
            if m == 0xff { i += 1; continue; }
            if m == 0xda || m == 0xd9 { break; }
            let n = u16::from_be_bytes([d[i + 2], d[i + 3]]) as usize;
            let e = i + 2 + n;
            if n < 2 || e > d.len() { break; }
            let b = &d[i + 4..e];
            match m {
                0xe1 if b.starts_with(b"Exif\0\0") && o.exif.is_none() => o.exif = Some(b[6..].to_vec()),
                0xe1 if b.starts_with(XMP_HEAD) && o.xmp.is_none() => o.xmp = Some(String::from_utf8_lossy(&b[XMP_HEAD.len()..]).into_owned()),
                0xe2 if b.starts_with(b"ICC_PROFILE\0") && b.len() > 14 => icc.push((b[12], b[14..].to_vec())),
                0xfe => o.comment = Some(String::from_utf8_lossy(b).trim_end_matches('\0').to_string()),
                _ => {}
            }
            o.segs.push((m, i, e));
            i = e;
        }
        o.data = i;
        icc.sort_by_key(|x| x.0);
        if !icc.is_empty() { o.icc = Some(icc.into_iter().flat_map(|x| x.1).collect()); }
        o
    }
}

/// Puts new parts into a JPEG file without touching the picture data. `None` keeps a part, `Some(None)` removes it.
#[derive(Default)]
pub struct JpegEdit { pub exif: Option<Option<Vec<u8>>>, pub xmp: Option<Option<String>>, pub comment: Option<Option<String>>, pub icc: Option<Option<Vec<u8>>>, pub strip_all: bool }

pub fn edit_jpeg(d: &[u8], e: &JpegEdit) -> Result<Vec<u8>, String> {
    if !d.starts_with(&[0xff, 0xd8]) { return Err("not a JPEG file".into()); }
    let p = JpegParts::read(d);
    let mut out = Vec::with_capacity(d.len() + 8192);
    out.extend([0xff, 0xd8]);
    let put = |out: &mut Vec<u8>, m: u8, parts: &[&[u8]]| -> Result<(), String> {
        let n: usize = parts.iter().map(|x| x.len()).sum::<usize>() + 2;
        if n > 65535 { return Err("the information is too long for this file".into()); }
        out.extend([0xff, m]); out.extend((n as u16).to_be_bytes()); for x in parts { out.extend(*x); }
        Ok(())
    };
    // JFIF first, as the standard asks
    let is = |m: u8, a: usize, s: &[u8]| m == 0xe1 && d[a + 4..].starts_with(s);
    let rest: Vec<_> = p.segs.iter().filter(|s| s.0 != 0xe0).collect();
    for s in p.segs.iter().filter(|s| s.0 == 0xe0) { out.extend(&d[s.1..s.2]); }
    if let Some(Some(x)) = &e.exif { put(&mut out, 0xe1, &[b"Exif\0\0", x])?; }
    let mut xmp_done = false;
    let mut write_xmp = |out: &mut Vec<u8>| -> Result<(), String> { if let (Some(Some(x)), false) = (&e.xmp, xmp_done) { put(out, 0xe1, &[XMP_HEAD, x.as_bytes()])?; } xmp_done = true; Ok(()) };
    for &&(m, a, b) in &rest {
        let app = (0xe1..=0xef).contains(&m);
        if e.strip_all && (m == 0xfe || (app && m != 0xee && !(m == 0xe2 && d[a + 4..].starts_with(b"ICC_PROFILE")))) { continue; }
        if is(m, a, b"Exif\0\0") { if e.exif.is_none() { out.extend(&d[a..b]); } write_xmp(&mut out)?; continue; }
        if is(m, a, XMP_HEAD) { if e.xmp.is_none() { out.extend(&d[a..b]); } else { write_xmp(&mut out)?; } continue; }
        if m == 0xfe && e.comment.is_some() { continue; }
        if m == 0xe2 && e.icc.is_some() && d[a + 4..].starts_with(b"ICC_PROFILE") { continue; }
        write_xmp(&mut out)?;
        out.extend(&d[a..b]);
    }
    write_xmp(&mut out)?;
    if let Some(Some(icc)) = &e.icc { let n = icc.len().div_ceil(65000); for (i, c) in icc.chunks(65000).enumerate() { put(&mut out, 0xe2, &[b"ICC_PROFILE\0", &[i as u8 + 1, n as u8], c])?; } }
    if let Some(Some(c)) = &e.comment { put(&mut out, 0xfe, &[c.as_bytes()])?; }
    out.extend(&d[p.data..]);
    Ok(out)
}

/// Replaces a file safely: writes a new one beside it first, then swaps. Keeps the file's date if asked.
pub fn replace_file(p: &Path, d: &[u8], keep_date: bool) -> Result<(), String> {
    let e = |x: std::io::Error| x.to_string();
    let old = std::fs::metadata(p).ok();
    if old.as_ref().is_some_and(|m| m.permissions().readonly()) { return Err("the file is read-only".into()); }
    let t = p.with_file_name(format!(".ppv-{}-{}", std::process::id(), p.file_name().unwrap_or_default().to_string_lossy()));
    let r = (|| {
        use std::io::Write;
        let mut f = std::fs::File::create(&t)?;
        f.write_all(d)?;
        if let (true, Some(m)) = (keep_date, old.as_ref().and_then(|m| m.modified().ok())) { let _ = f.set_modified(m); }
        f.sync_all()?;
        drop(f);
        if let Some(m) = &old { let _ = std::fs::set_permissions(&t, m.permissions()); }
        std::fs::rename(&t, p)
    })();
    if r.is_err() { let _ = std::fs::remove_file(&t); }
    r.map_err(e)
}

fn u16_at(e: &[u8], i: usize, le: bool) -> Option<u16> { let b = [*e.get(i)?, *e.get(i + 1)?]; Some(if le { u16::from_le_bytes(b) } else { u16::from_be_bytes(b) }) }
fn u32_at(e: &[u8], i: usize, le: bool) -> Option<u32> { let b = e.get(i..i + 4)?.try_into().ok()?; Some(if le { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) }) }
/// Position of a tag's entry in the first directory of a TIFF or EXIF block.
fn tag(e: &[u8], id: u16) -> Option<(usize, bool)> {
    let le = match e.get(..2)? { b"II" => true, b"MM" => false, _ => return None };
    let a = u32_at(e, 4, le)? as usize;
    let n = u16_at(e, a, le)? as usize;
    (0..n).map(|i| a + 2 + i * 12).find(|i| u16_at(e, *i, le) == Some(id)).map(|i| (i, le))
}
/// The EXIF block of a JPEG.
pub fn exif_of(d: &[u8]) -> Option<Vec<u8>> { JpegParts::read(d).exif }
pub fn orientation(e: &[u8]) -> u8 { tag(e, 0x112).and_then(|(i, le)| u16_at(e, i + 8, le)).filter(|o| (1..=8).contains(o)).unwrap_or(1) as u8 }
/// Changes the orientation inside an EXIF block. False if the block has none.
pub fn set_orientation(e: &mut [u8], o: u8) -> bool {
    let Some((i, le)) = tag(e, 0x112) else { return false };
    let b = if le { (o as u16).to_le_bytes() } else { (o as u16).to_be_bytes() };
    if i + 10 > e.len() { return false; }
    e[i + 8..i + 10].copy_from_slice(&b);
    true
}
/// Moves the dates inside an EXIF block by some seconds (for a camera with a wrong clock). Returns how many dates were changed.
pub fn shift_dates(e: &mut [u8], secs: i64) -> usize {
    let mut at = vec![]; if let Some((i, le)) = tag(e, 0x132) { at.push((i, le)); }
    if let Some((i, le)) = tag(e, 0x8769) { if let Some(a) = u32_at(e, i + 8, le).map(|a| a as usize) { let n = u16_at(e, a, le).unwrap_or(0) as usize; for k in 0..n { let j = a + 2 + k * 12; if matches!(u16_at(e, j, le), Some(0x9003 | 0x9004)) { at.push((j, le)); } } } }
    let mut n = 0;
    for (i, le) in at { let Some(o) = u32_at(e, i + 8, le).map(|o| o as usize) else { continue }; let Some(b) = e.get(o..o + 19) else { continue }; let Some(t) = std::str::from_utf8(b).ok().and_then(parse_date) else { continue }; let d = date_parts(t + secs); let s = format!("{:04}:{:02}:{:02} {:02}:{:02}:{:02}", d[0], d[1], d[2], d[3], d[4], d[5]); if s.len() == 19 { e[o..o + 19].copy_from_slice(s.as_bytes()); n += 1; } }
    n
}
/// The same for a JPEG file on the disk.
pub fn shift_file(p: &Path, secs: i64) -> Result<(), String> {
    let d = std::fs::read(p).map_err(|e| e.to_string())?; let mut e = exif_of(&d).ok_or("no date inside the picture")?; if shift_dates(&mut e, secs) == 0 { return Err("no date inside the picture".into()); }
    replace_file(p, &edit_jpeg(&d, &JpegEdit { exif: Some(Some(e)), ..Default::default() })?, true)
}
/// Cuts off the old small picture inside an EXIF block, because it no longer fits after editing.
pub fn drop_thumb(e: &mut [u8]) {
    let le = match e.get(..2) { Some(b"II") => true, Some(b"MM") => false, _ => return };
    if let Some(a) = u32_at(e, 4, le) { if let Some(n) = u16_at(e, a as usize, le) { let i = a as usize + 2 + n as usize * 12; if i + 4 <= e.len() { e[i..i + 4].fill(0); } } }
}
/// An EXIF block with only the orientation, for files that have none.
pub fn small_exif(o: u8) -> Vec<u8> { let mut e = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0".to_vec(); e.extend([o, 0, 0, 0, 0, 0, 0, 0]); e }

/// What the app knows about one picture.
#[derive(Clone, Default, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct Info {
    pub taken: i64, pub make: String, pub model: String, pub lens: String,
    pub shutter: f32, pub aperture: f32, pub iso: u32, pub focal: f32,
    pub gps: Option<(f64, f64)>,
    pub w: usize, pub h: usize,
    /// 0 to 5 stars, -1 rejected
    pub rating: i8,
    /// 0 none, 1 red, 2 yellow, 3 green, 4 blue, 5 purple
    pub label: u8,
    /// keywords written by the user, like "heron"
    #[serde(default)] pub words: Vec<String>,
}
pub const LABELS: [&str; 6] = ["", "Red", "Yellow", "Green", "Blue", "Purple"];

pub fn sidecars(p: &Path) -> [PathBuf; 2] { let mut n = p.file_name().unwrap_or_default().to_os_string(); n.push(".xmp"); [p.with_extension("xmp"), p.with_file_name(n)] }

/// Value of a simple XMP property, written as an attribute or as an element.
fn xmp_get(x: &str, key: &str) -> Option<String> {
    let mut i = 0;
    while let Some(k) = x[i..].find(key) {
        let a = i + k; let r = &x[a + key.len()..]; i = a + key.len();
        if !x[..a].ends_with(|c: char| c.is_whitespace() || c == '<') { continue; }
        let t = r.trim_start();
        if let Some(t) = t.strip_prefix('=') { let t = t.trim_start(); let q = t.chars().next()?; if q == '"' || q == '\'' { return t[1..].split(q).next().map(|s| s.to_string()); } }
        if x[..a].ends_with('<') { if let Some(t) = r.strip_prefix('>') { return t.split('<').next().map(|s| s.trim().to_string()); } }
    }
    None
}
/// Sets or removes a simple property and leaves everything else as it was.
fn xmp_set(x: &str, key: &str, v: Option<&str>) -> String {
    let mut x = x.to_string();
    // remove the old value, in both ways of writing
    while let Some(a) = x.find(&format!("<{key}>")) { let e = format!("</{key}>"); let Some(b) = x[a..].find(&e) else { break }; x.replace_range(a..a + b + e.len(), ""); }
    let mut i = 0;
    while let Some(k) = x[i..].find(key) {
        let a = i + k; i = a + key.len();
        let r = &x[i..]; let t = r.trim_start();
        if !x[..a].ends_with(char::is_whitespace) || !t.starts_with('=') { continue; }
        let t2 = t[1..].trim_start(); let Some(q) = t2.chars().next().filter(|q| *q == '"' || *q == '\'') else { continue };
        let Some(n) = t2[1..].find(q) else { continue };
        let end = x.len() - t2.len() + 1 + n + 1;
        let s = x[..a].trim_end().len();
        x.replace_range(s..end, ""); i = s;
    }
    let Some(v) = v else { return x };
    if !x.contains("<rdf:Description") {
        x = "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n  <rdf:Description rdf:about=\"\">\n  </rdf:Description>\n </rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>".into();
    }
    let a = x.find("<rdf:Description").unwrap() + "<rdf:Description".len();
    let ns = if x.contains("xmlns:xmp=") && x[a..].split('>').next().is_some_and(|t| t.contains("xmlns:xmp=")) || x[..a].contains("xmlns:xmp=") { "" } else { " xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\"" };
    x.insert_str(a, &format!("{ns} {key}=\"{v}\""));
    x
}
fn stars(x: &str) -> (Option<i8>, Option<u8>) {
    let r = xmp_get(x, "xmp:Rating").or_else(|| xmp_get(x, "xap:Rating")).and_then(|v| v.parse::<f32>().ok()).map(|v| (v.round() as i8).clamp(-1, 5));
    let l = xmp_get(x, "xmp:Label").or_else(|| xmp_get(x, "xap:Label")).map(|v| LABELS.iter().position(|n| n.eq_ignore_ascii_case(&v)).unwrap_or(0) as u8);
    (r, l)
}

fn plain(s: &str) -> String { s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&#39;", "'").replace("&amp;", "&") }
fn escaped(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;") }
/// Keywords (dc:subject), or nothing if the text has no such list.
fn words(x: &str) -> Option<Vec<String>> {
    let a = x.find("<dc:subject")?; let e = &x[a..]; let head = e.find('>')?; if e[..head].ends_with('/') { return Some(vec![]); } let e = &e[head..e.find("</dc:subject>")?];
    let mut v: Vec<String> = vec![]; for p in e.split("<rdf:li").skip(1) { if let Some(t) = p.split_once('>').and_then(|t| t.1.split("</rdf:li>").next()) { let t = plain(t.trim()); if !t.is_empty() && !v.contains(&t) { v.push(t); } } } Some(v)
}
/// Writes the keywords and leaves everything else as it was. Lightroom, Bridge and digiKam read the same list.
fn set_words(x: &str, v: &[String]) -> String {
    let mut x = x.to_string();
    if let Some(a) = x.find("<dc:subject") { let n = x[a..].find("</dc:subject>").map(|n| n + 13).or_else(|| x[a..].find("/>").map(|n| n + 2)); if let Some(n) = n { x.replace_range(a..a + n, ""); } }
    if v.is_empty() { return x; }
    if !x.contains("<rdf:Description") { x = xmp_set(&xmp_set("", "xmp:Rating", Some("0")), "xmp:Rating", None); }
    let a = x.find("<rdf:Description").unwrap(); let Some(n) = x[a..].find('>') else { return x }; let end = a + n;
    // <rdf:Description ... /> has no room inside: open it
    let list = format!("\n   <dc:subject>\n    <rdf:Bag>\n{}    </rdf:Bag>\n   </dc:subject>", v.iter().map(|w| format!("     <rdf:li>{}</rdf:li>\n", escaped(w))).collect::<String>());
    if x[..end].ends_with('/') { x.replace_range(end - 1..=end, &format!(">{list}\n  </rdf:Description>")); } else { x.insert_str(end + 1, &list); }
    if !x[..end].contains("xmlns:dc=") { x.insert_str(a + "<rdf:Description".len(), " xmlns:dc=\"http://purl.org/dc/elements/1.1/\""); }
    x
}
/// Reads the information of one file. Only small parts of the file are read, so this is quick.
pub fn read(p: &Path) -> Info {
    let mut i = Info::default();
    if let Ok(d) = decode::map(p) {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut x = None;
            if d.starts_with(&[0xff, 0xd8]) {
                let s = JpegParts::read(&d);
                if let Some(e) = s.exif { exif_into(&mut i, e); }
                if let Ok(h) = turbojpeg::read_header(&d) { (i.w, i.h) = (h.width, h.height); }
                x = s.xmp;
            } else if decode::is_raw(p) {
                if let Ok(r) = raw::Raw::open(&d) {
                    let c = r.info();
                    i = Info { taken: 0, make: c.make(), model: c.model(), lens: c.lens(), shutter: c.shutter, aperture: c.aperture, iso: c.iso.max(0) as u32, focal: c.focal, gps: (c.has_gps != 0).then_some((c.lat, c.lon)), w: c.width as usize, h: c.height as usize, ..Default::default() };
                    // LibRaw gives the camera's clock as if it were this computer's local time; the text in the file is exact
                    if let Some(t) = tiff_date(&d) { i.taken = t; } else if c.time > 0 { i.taken = c.time; }
                    if c.orientation() >= 5 { std::mem::swap(&mut i.w, &mut i.h); }
                }
                if let Some((t, le)) = tag(&d, 700) { if let (Some(n), Some(a)) = (u32_at(&d, t + 4, le), u32_at(&d, t + 8, le)) { x = d.get(a as usize..(a as usize).saturating_add(n as usize)).map(|b| String::from_utf8_lossy(b).into_owned()); } }
            } else if d.len() < 80_000_000 {
                if let Ok(e) = exif::Reader::new().continue_on_error(true).read_from_container(&mut std::io::Cursor::new(&d[..])).or_else(|e| e.distill_partial_result(|_| {})) { exif_fields(&mut i, &e); }
                if let Some(a) = find(&d[..d.len().min(4_000_000)], b"<x:xmpmeta") { if let Some(b) = find(&d[a..d.len().min(a + 1_000_000)], b"</x:xmpmeta>") { x = Some(String::from_utf8_lossy(&d[a..a + b]).into_owned()); } }
            }
            if let Some(x) = x { i.words = words(&x).unwrap_or_default(); let (r, l) = stars(&x); i.rating = r.unwrap_or(i.rating); i.label = l.unwrap_or(0); }
        }));
    }
    if !decode::is_jpeg(p) || sidecars(p)[1].exists() {
        for s in sidecars(p) { if decode::is_jpeg(p) && s == sidecars(p)[0] { continue; } if let Ok(x) = std::fs::read_to_string(&s) { let (r, l) = stars(&x); if let Some(r) = r { i.rating = r; } if let Some(l) = l { i.label = l; } if let Some(w) = words(&x) { i.words = w; } } }
    }
    i
}
fn find(d: &[u8], s: &[u8]) -> Option<usize> { d.windows(s.len()).position(|w| w == s) }

fn exif_into(i: &mut Info, e: Vec<u8>) { if let Ok(x) = exif::Reader::new().continue_on_error(true).read_raw(e).or_else(|e| e.distill_partial_result(|_| {})) { exif_fields(i, &x); } }
fn exif_fields(i: &mut Info, x: &exif::Exif) {
    use exif::{In, Tag, Value};
    let s = |t| x.get_field(t, In::PRIMARY).and_then(|f| if let Value::Ascii(v) = &f.value { v.first().map(|b| String::from_utf8_lossy(b).trim_matches(['\0', ' ']).to_string()) } else { None }).unwrap_or_default();
    let r = |t| x.get_field(t, In::PRIMARY).and_then(|f| if let Value::Rational(v) = &f.value { v.first().filter(|q| q.denom != 0).map(|q| q.to_f32()) } else { None }).unwrap_or(0.0);
    i.make = s(Tag::Make); i.model = s(Tag::Model); i.lens = s(Tag::LensModel);
    i.shutter = r(Tag::ExposureTime); i.aperture = r(Tag::FNumber); i.focal = r(Tag::FocalLength);
    i.iso = x.get_field(Tag::PhotographicSensitivity, In::PRIMARY).and_then(|f| f.value.get_uint(0)).unwrap_or(0);
    i.taken = [Tag::DateTimeOriginal, Tag::DateTimeDigitized, Tag::DateTime].into_iter().find_map(|t| parse_date(&s(t))).unwrap_or(0);
    let g = |t, rf, neg: u8| -> Option<f64> { let f = x.get_field(t, In::PRIMARY)?; let Value::Rational(v) = &f.value else { return None }; if v.len() < 3 { return None; } let d = v[0].to_f64() + v[1].to_f64() / 60.0 + v[2].to_f64() / 3600.0; let n = matches!(x.get_field(rf, In::PRIMARY).map(|f| &f.value), Some(Value::Ascii(a)) if a.first().and_then(|b| b.first()) == Some(&neg)); Some(if n { -d } else { d }) };
    i.gps = g(Tag::GPSLatitude, Tag::GPSLatitudeRef, b'S').zip(g(Tag::GPSLongitude, Tag::GPSLongitudeRef, b'W')).filter(|p| p.0.is_finite() && p.1.is_finite() && *p != (0.0, 0.0));
}
/// The date written in a TIFF-like RAW file (tag DateTimeOriginal in the EXIF directory, or DateTime).
fn tiff_date(d: &[u8]) -> Option<i64> {
    let (i, le) = tag(d, 0x8769)?;
    let a = u32_at(d, i + 8, le)? as usize;
    let n = u16_at(d, a, le)? as usize;
    let j = (0..n).map(|k| a + 2 + k * 12).find(|k| u16_at(d, *k, le) == Some(0x9003))?;
    let o = u32_at(d, j + 8, le)? as usize;
    parse_date(std::str::from_utf8(d.get(o..o + 19)?).ok()?)
}

/// Seconds since 1970 for a date written as 2026:12:25 14:03:09, taken as it stands (camera time).
pub fn parse_date(s: &str) -> Option<i64> {
    let v: Vec<i64> = s.split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).filter_map(|x| x.parse().ok()).collect();
    if v.len() < 3 || v[0] < 1800 || !(1..=12).contains(&v[1]) || !(1..=31).contains(&v[2]) { return None; }
    let (y, m, d) = (if v[1] <= 2 { v[0] - 1 } else { v[0] }, v[1], v[2]);
    let era = y.div_euclid(400); let yoe = y - era * 400; let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let days = era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468;
    let g = |i: usize| v.get(i).copied().unwrap_or(0);
    Some(days * 86400 + g(3) * 3600 + g(4) * 60 + g(5))
}
pub fn date_parts(t: i64) -> [i64; 6] {
    let (days, s) = (t.div_euclid(86400), t.rem_euclid(86400));
    let z = days + 719468; let era = z.div_euclid(146097); let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153; let m = if mp < 10 { mp + 3 } else { mp - 9 };
    [yoe + era * 400 + (m <= 2) as i64, m, doy - (153 * mp + 2) / 5 + 1, s / 3600, s / 60 % 60, s % 60]
}
pub fn date_text(t: i64) -> String { if t == 0 { return String::new(); } let d = date_parts(t); format!("{:04}-{:02}-{:02} {:02}:{:02}", d[0], d[1], d[2], d[3], d[4]) }

/// Every EXIF line, for the information window.
pub fn all_fields(p: &Path) -> Vec<(String, String)> {
    let Ok(d) = decode::map(p) else { return vec![] };
    let mut r = exif::Reader::new(); r.continue_on_error(true);
    let x = if d.starts_with(&[0xff, 0xd8]) { JpegParts::read(&d).exif.and_then(|e| r.read_raw(e).or_else(|e| e.distill_partial_result(|_| {})).ok()) }
        else if d.starts_with(b"II") || d.starts_with(b"MM") { r.read_raw(d[..d.len().min(3_000_000)].to_vec()).or_else(|e| e.distill_partial_result(|_| {})).ok() }
        else { r.read_from_container(&mut std::io::Cursor::new(&d[..])).or_else(|e| e.distill_partial_result(|_| {})).ok() };
    x.map(|x| x.fields().filter(|f| f.tag.number() != 0x927c && f.tag.description().is_some()).map(|f| { let mut v = f.display_value().with_unit(&x).to_string(); if v.chars().count() > 160 { v = v.chars().take(160).collect::<String>() + "…"; } (f.tag.to_string(), v) }).collect()).unwrap_or_default()
}

/// Puts stars and label into the bytes of a JPEG file.
pub fn with_rating(d: &[u8], rating: i8, label: u8) -> Result<Vec<u8>, String> {
    let x = JpegParts::read(d).xmp.unwrap_or_default();
    edit_jpeg(d, &JpegEdit { xmp: Some(Some(set_stars(&x, rating, label))), ..Default::default() })
}
fn set_stars(x: &str, rating: i8, label: u8) -> String { let x = xmp_set(x, "xmp:Label", (label > 0).then(|| LABELS[label.min(5) as usize])); xmp_set(&x, "xmp:Rating", Some(&rating.to_string())) }

/// Saves stars and label. JPEG: inside the file (or beside it, if wished). All others: in a small .xmp file beside the picture.
pub fn write_rating(p: &Path, rating: i8, label: u8, jpeg_inside: bool) -> Result<(), String> { change_xmp(p, jpeg_inside, |x| set_stars(x, rating, label)) }
/// Saves the keywords in the same place.
pub fn write_words(p: &Path, v: &[String], jpeg_inside: bool) -> Result<(), String> { change_xmp(p, jpeg_inside, |x| set_words(x, v)) }
fn change_xmp(p: &Path, jpeg_inside: bool, set: impl Fn(&str) -> String) -> Result<(), String> {
    // one after the other: two quick changes of the same file must not overwrite each other
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(()); let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let side = &sidecars(p)[1];
    if decode::is_jpeg(p) && jpeg_inside {
        let d = std::fs::read(p).map_err(|e| e.to_string())?; let x = JpegParts::read(&d).xmp.unwrap_or_default();
        replace_file(p, &edit_jpeg(&d, &JpegEdit { xmp: Some(Some(set(&x))), ..Default::default() })?, true)?;
        // an older file beside the picture must not disagree
        if let Ok(x) = std::fs::read_to_string(side) { replace_file(side, set(&x).as_bytes(), false)?; }
        return Ok(());
    }
    // RAW files use name.xmp like Adobe programs do; others name.ext.xmp, so that two pictures never share one
    let [a, b] = sidecars(p);
    let f = if decode::is_raw(p) { if b.exists() && !a.exists() { b } else { a } } else { b };
    let old = std::fs::read_to_string(&f).unwrap_or_default();
    replace_file(&f, set(&old).as_bytes(), false)
}

pub fn shutter_text(s: f32) -> String { if s <= 0.0 { String::new() } else if s < 0.3 { format!("1/{:.0} s", 1.0 / s) } else { format!("{} s", (s * 10.0).round() / 10.0) } }
/// One line such as "NIKON Z 9 · 1/2000 s · f/5.6 · ISO 800 · 600 mm".
pub fn line(i: &Info) -> String {
    let mut v = vec![];
    if !i.model.is_empty() { v.push(i.model.clone()); }
    if i.shutter > 0.0 { v.push(shutter_text(i.shutter)); }
    if i.aperture > 0.0 { v.push(format!("f/{}", (i.aperture * 10.0).round() / 10.0)); }
    if i.iso > 0 { v.push(format!("ISO {}", i.iso)); }
    if i.focal > 0.0 { v.push(format!("{:.0} mm", i.focal)); }
    v.join("  ·  ")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keywords() {
        let v = |s: &str| s.split(',').map(|x| x.to_string()).collect::<Vec<_>>();
        let a = set_words("", &v("Diệc xám,a & b <c>")); assert_eq!(words(&a).unwrap(), v("Diệc xám,a & b <c>")); assert_eq!(words(&set_words(&a, &v("x"))).unwrap(), v("x")); assert_eq!(words(&set_words(&a, &[])), None);
        // stars and keywords do not disturb each other, also in a list that Lightroom wrote
        let b = set_stars(&a, 4, 2); assert_eq!(stars(&b), (Some(4), Some(2))); assert_eq!(words(&b).unwrap().len(), 2); assert_eq!(stars(&set_words(&b, &v("y,z"))), (Some(4), Some(2)));
        let l = "<x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='r'><rdf:Description rdf:about='' xmlns:crs='c' crs:Exposure='1'/></rdf:RDF></x:xmpmeta>"; let c = set_words(l, &v("egret")); assert!(c.contains("crs:Exposure='1'") && c.contains("</rdf:Description>") && !c.contains("/>")); assert_eq!(words(&c).unwrap(), v("egret"));
        let f = std::env::temp_dir().join(format!("ppv-kw-{}.jpg", std::process::id())); std::fs::write(&f, crate::save::jpeg(&decode::Pic::new(32, 32, [9, 9, 9, 255]), 90).unwrap()).unwrap();
        write_rating(&f, 3, 1, true).unwrap(); write_words(&f, &v("cò trắng,bay"), true).unwrap(); write_rating(&f, 5, 1, true).unwrap(); let i = read(&f); assert_eq!((i.rating, i.label, i.words), (5, 1, v("cò trắng,bay"))); decode::open(&f, 0, false).unwrap(); std::fs::remove_file(f).unwrap();
        let n = std::env::temp_dir().join(format!("ppv-kw-{}.nef", std::process::id())); write_words(&n, &v("q"), true).unwrap(); write_rating(&n, 2, 0, true).unwrap(); let i = read(&n); assert_eq!((i.rating, i.words), (2, v("q"))); std::fs::remove_file(n.with_extension("xmp")).unwrap();
    }
    #[test]
    fn dates_move() {
        let d = "2026:12:31 23:30:00"; let mut e = b"II*\0\x08\0\0\0\x02\0".to_vec();
        e.extend([0x32, 1, 2, 0, 20, 0, 0, 0, 60, 0, 0, 0, 0x69, 0x87, 4, 0, 1, 0, 0, 0, 38, 0, 0, 0, 0, 0, 0, 0]); assert_eq!(e.len(), 38);
        e.extend([1, 0, 3, 0x90, 2, 0, 20, 0, 0, 0, 80, 0, 0, 0, 0, 0, 0, 0]); e.resize(60, 0); for _ in 0..2 { e.extend(d.bytes()); e.push(0); }
        assert_eq!(shift_dates(&mut e, 3600), 2); assert_eq!(&e[60..79], b"2027:01:01 00:30:00"); assert_eq!(&e[80..99], b"2027:01:01 00:30:00");
    }
    #[test]
    fn xmp_keeps_the_rest() {
        let old = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="r"><rdf:Description rdf:about="" xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmlns:crs="c" xmp:Rating="2" crs:Exposure2012="+0.50"><xmp:Label>Red</xmp:Label><dc:subject>x</dc:subject></rdf:Description></rdf:RDF></x:xmpmeta>"#;
        assert_eq!(stars(old), (Some(2), Some(1)));
        let n = xmp_set(&xmp_set(old, "xmp:Label", None), "xmp:Rating", Some("5"));
        assert_eq!(stars(&n), (Some(5), None));
        assert!(n.contains(r#"crs:Exposure2012="+0.50""#) && n.contains("<dc:subject>x</dc:subject>") && n.matches("xmlns:xmp=").count() == 1 && n.matches("Rating").count() == 1);
        let f = xmp_set("", "xmp:Rating", Some("-1"));
        assert_eq!(stars(&f).0, Some(-1));
        assert!(f.contains("xmlns:xmp"));
    }
    #[test]
    fn dates() {
        let t = parse_date("2026:12:25 14:03:09").unwrap();
        assert_eq!(date_parts(t), [2026, 12, 25, 14, 3, 9]);
        assert_eq!(t, 1798207389);
        assert_eq!(parse_date("0000:00:00 00:00:00"), None);
        for d in [0i64, 951782400, 4102444800, -86400] { let p = date_parts(d); assert_eq!(parse_date(&format!("{}:{}:{}", p[0], p[1], p[2])), Some(d)); }
    }
    #[test]
    fn jpeg_rating_keeps_pixels() {
        let img = turbojpeg::Image { pixels: &vec![90u8; 64 * 48 * 3][..], width: 64, pitch: 192, height: 48, format: turbojpeg::PixelFormat::RGB };
        let j = turbojpeg::compress(img, 90, turbojpeg::Subsamp::Sub2x2).unwrap().to_vec();
        let p = std::env::temp_dir().join(format!("ppv-t-{}.jpg", std::process::id()));
        std::fs::write(&p, &j).unwrap();
        write_rating(&p, 4, 3, true).unwrap();
        let i = read(&p); assert_eq!((i.rating, i.label, i.w, i.h), (4, 3, 64, 48));
        write_rating(&p, 0, 0, true).unwrap(); write_rating(&p, 5, 0, true).unwrap();
        let i = read(&p); assert_eq!((i.rating, i.label), (5, 0));
        let d = std::fs::read(&p).unwrap(); let (a, b) = (JpegParts::read(&j), JpegParts::read(&d)); assert_eq!(j[a.data..], d[b.data..]);
        std::fs::remove_file(p).unwrap();
    }
    #[test]
    fn orientation_in_exif() { let mut e = small_exif(6); assert_eq!(orientation(&e), 6); assert!(set_orientation(&mut e, 3)); assert_eq!(orientation(&e), 3); drop_thumb(&mut e); assert_eq!(orientation(&e), 3); }
}
