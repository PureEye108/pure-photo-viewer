//! More jobs with many files: photos from a memory card, a slide show as a web page, files with several pages, small copies for e-mail.
use crate::{batch::{new_name, Progress}, decode::{self, Pic}, meta, save};
use std::{collections::HashMap, path::{Path, PathBuf}, sync::atomic::Ordering::SeqCst};

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Import { pub to: Option<PathBuf>, /// folders that are made inside, may contain /, {bird} and {trip}
    pub order: String, pub name: String, pub start: usize, pub raw: bool, pub jpeg: bool, pub videos: bool, pub open: bool, pub trip: String, /// look at the birds before copying
    pub check: bool, /// write the names as keywords into the copies
    pub words: bool, /// language of the folder names: 0 that of the app, 1 English, 2 Vietnamese, 3 Latin
    pub tongue: u8 }
impl Default for Import { fn default() -> Self { Import { to: None, order: "{year}/{month}/{bird} - {trip}".into(), name: "{name}".into(), start: 1, raw: true, jpeg: true, videos: true, open: true, trip: String::new(), check: true, words: true, tongue: 0 } } }
impl Import { pub fn wants(&self, p: &Path) -> bool { [self.raw, self.jpeg, self.videos][kind(p)] } }
/// What is written for {bird}, other names of it, and the keywords for the copy.
#[derive(Clone, Default, Debug)]
pub struct Label { pub name: String, pub also: Vec<String>, pub words: Vec<String> }
const VIDEO: [&str; 9] = ["mov", "mp4", "avi", "mts", "m2ts", "m4v", "mxf", "nev", "3gp"];
/// 0 RAW, 1 another picture, 2 a film.
pub fn kind(p: &Path) -> usize { if VIDEO.contains(&decode::ext(p).as_str()) { 2 } else if decode::is_raw(p) { 0 } else { 1 } }
/// The folder for a file. A folder that already has another name of the same bird is used again.
pub fn folder(o: &Import, f: &Path, n: usize, i: &meta::Info, b: Option<&Label>, seen: &mut HashMap<(PathBuf, String), String>) -> PathBuf {
    let safe = |s: &str| s.replace(['/', '\\'], "-").replace('{', "(").replace('}', ")"); let trip = safe(o.trip.trim()); let mut d = o.to.clone().unwrap_or_default();
    for part in o.order.split(['/', '\\']).filter(|s| !s.trim().is_empty()) {
        let make = |bird: &str| -> String { let s = part.replace("{trip}", &trip).replace("{bird}", &safe(bird)); if s == part { return new_name(part, f, n, i); } let s = s.trim_matches(|c: char| c.is_whitespace() || "-_,".contains(c)); if s.is_empty() { String::new() } else { new_name(s, f, n, i) } };
        let mut s = make(b.map(|b| b.name.as_str()).unwrap_or_default()); if s.is_empty() { continue; }
        if let (true, Some(b)) = (part.contains("{bird}"), b) { s = seen.entry((d.clone(), s.clone())).or_insert_with(|| { if d.join(&s).is_dir() { return s.clone(); } /* in a folder for each bird, also names like "Duck - Indian Spot-billed Duck" */ let own = part.trim() == "{bird}"; let want: Vec<String> = b.also.iter().filter(|a| !a.is_empty()).map(|a| crate::know::plain(&make(a))).collect(); std::fs::read_dir(&d).ok().and_then(|r| r.flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().into_owned()).filter(|x| { let x = format!(" {} ", crate::know::plain(x)); want.iter().any(|w| x.trim() == w || (own && x.contains(&format!(" {w} ")))) }).min_by_key(|x| x.chars().count())).unwrap_or(s.clone()) }).clone(); }
        d.push(s);
    }
    d
}

/// All photos (and films) below a folder. Small preview files of the camera are left out.
#[cfg(test)] pub fn on_card(d: &Path, videos: bool) -> Vec<PathBuf> { read_card(d, videos, |_, _| true) }
/// The same, and tells the kind and size of every file as soon as it is found. Stops when `f` says no.
pub fn read_card(d: &Path, videos: bool, mut f: impl FnMut(usize, u64) -> bool) -> Vec<PathBuf> {
    let mut v = vec![]; let mut todo = vec![d.to_path_buf()];
    // a card, or a hard disk with photos of a camera: only the folders that cameras make, not everything else on the disk
    if d.join("DCIM").is_dir() { todo = ["DCIM", "PRIVATE", "CLIP", "XDROOT", "NCFL", "MISC", "VIDEO", "AVCHD"].iter().map(|n| d.join(n)).filter(|p| p.is_dir()).collect(); }
    while let Some(d) = todo.pop() {
        let Ok(r) = std::fs::read_dir(&d) else { continue };
        for e in r.flatten() {
            let n = e.file_name().to_string_lossy().to_lowercase(); if n.starts_with('.') || n.starts_with('$') || n == "system volume information" { continue; }
            let Ok(k) = e.file_type() else { continue }; let p = e.path();
            if k.is_dir() { todo.push(p); } else if k.is_file() && (decode::is_picture(&p) || videos && VIDEO.contains(&decode::ext(&p).as_str())) { /* the size comes with the list of the folder, so the file is not opened */ if !f(kind(&p), e.metadata().map(|m| m.len()).unwrap_or(0)) { return v; } v.push(p); }
        }
        if v.len() > 200_000 { break; }
    }
    v.sort(); v
}
/// Copies a file completely or not at all, and keeps its date. Makes the folder.
pub fn copy_file(f: &Path, t: &Path) -> Result<(), String> {
    let e = |x: std::io::Error| x.to_string(); let m = std::fs::metadata(f).map_err(e)?; if let Some(d) = t.parent() { std::fs::create_dir_all(d).map_err(e)?; }
    let part = t.with_file_name(format!("{}.part", t.file_name().unwrap_or_default().to_string_lossy()));
    let done = std::fs::copy(f, &part).map_err(e).and_then(|k| if k == m.len() { Ok(()) } else { Err("the copy is not complete".to_string()) });
    if let Err(x) = done { let _ = std::fs::remove_file(&part); return Err(x); }
    if let Ok(q) = m.modified() { let _ = std::fs::File::options().write(true).open(&part).and_then(|f| f.set_modified(q)); }
    std::fs::rename(&part, t).map_err(e)
}
/// Was this file copied before? A copy that got stars or keywords later has another size, but the same date of the picture.
fn same_file(a: &Path, b: &Path, m: &std::fs::Metadata) -> bool { let Ok(x) = std::fs::metadata(b) else { return false }; x.len() == m.len() || (kind(a) == 1 && x.len().abs_diff(m.len()) < 200_000 && { let (i, j) = (meta::read(a), meta::read(b)); i.taken != 0 && i.taken == j.taken && i.model == j.model && (i.w, i.h) == (j.w, j.h) }) }
/// What is known about a file; without a date inside, the date of the file is used.
pub fn dated(f: &Path) -> meta::Info { let mut i = if decode::is_picture(f) { meta::read(f) } else { Default::default() }; if i.taken == 0 { i.taken = std::fs::metadata(f).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| crate::ui::local_time(d.as_secs() as i64)).unwrap_or(0); } i }
/// Copies photos from a card. The card is never changed. Files that are already there with the same name and size are skipped. Returns old and new names and the number of skipped ones.
pub fn import(files: &[PathBuf], o: &Import, birds: &HashMap<PathBuf, Label>, inside: bool, pr: &Progress) -> Result<(Vec<(PathBuf, PathBuf)>, usize), String> {
    if o.to.is_none() { return Err("no folder".into()); } let mut seen = HashMap::new(); pr.all.store(files.len(), SeqCst); let (mut new, mut same) = (vec![], 0);
    for (n, f) in files.iter().enumerate() {
        if pr.stop.load(SeqCst) { break; }
        *pr.note.lock().unwrap() = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let r = (|| -> Result<Option<PathBuf>, String> {
            let e = |x: std::io::Error| x.to_string(); let m = std::fs::metadata(f).map_err(e)?;
            let i = dated(f);
            let bird = birds.get(f); let d = folder(o, f, n + o.start, &i, bird, &mut seen); let name = o.name.replace("{trip}", &o.trip).replace("{bird}", bird.map(|b| b.name.as_str()).unwrap_or_default());
            let ext = f.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default(); let mut t = d.join(format!("{}{ext}", new_name(&name, f, n + o.start, &i)));
            if same_file(f, &t, &m) { return Ok(None); }
            t = save::free_name(&t); copy_file(f, &t)?;
            if decode::is_raw(f) { for (s, q) in meta::sidecars(f).into_iter().zip(meta::sidecars(&t)) { if s.exists() && !q.exists() { let _ = std::fs::copy(&s, &q); } } }
            if let Some(b) = bird.filter(|b| !b.words.is_empty() && kind(f) < 2) { let mut w = meta::read(&t).words; for x in &b.words { if !w.iter().any(|k| k.to_lowercase() == x.to_lowercase()) { w.push(x.clone()); } } if let Err(x) = meta::write_words(&t, &w, inside) { pr.errors.lock().unwrap().push(format!("{}: {x}", t.display())); } }
            Ok(Some(t))
        })();
        match r { Ok(Some(t)) => new.push((f.clone(), t)), Ok(None) => same += 1, Err(x) => pr.errors.lock().unwrap().push(format!("{}: {x}", f.display())) }
        pr.done.fetch_add(1, SeqCst);
    }
    Ok((new, same))
}

fn small(f: &Path, side: usize) -> Result<Pic, String> { let s = decode::open(f, side, false)?.pic; let (w, h) = s.fit(side, side); Ok(if w < s.w { s.resized(w, h) } else { s }) }
/// Small JPEG copies in a new folder, for e-mail and chat.
pub fn small_copies(files: &[PathBuf], side: usize, dir: &Path, pr: &Progress) -> Result<u64, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?; pr.all.store(files.len(), SeqCst); let mut all = 0;
    for f in files { if pr.stop.load(SeqCst) { break; } match small(f, side).and_then(|p| save::jpeg(&p, 86)) { Ok(j) => { all += j.len() as u64; std::fs::write(save::free_name(&dir.join(format!("{}.jpg", f.file_stem().unwrap_or_default().to_string_lossy()))), j).map_err(|e| e.to_string())?; } Err(e) => pr.errors.lock().unwrap().push(format!("{}: {e}", f.display())) } pr.done.fetch_add(1, SeqCst); }
    Ok(all)
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Show { pub title: String, pub side: usize, pub secs: f32, pub names: bool, pub again: bool, pub walk: bool }
impl Default for Show { fn default() -> Self { Show { title: String::new(), side: 1920, secs: 5.0, names: false, again: true, walk: false } } }
/// A slide show in one file that every web browser can play, without the internet.
pub fn web_show(files: &[PathBuf], music: &[PathBuf], o: &Show, to: &Path, pr: &Progress) -> Result<(), String> {
    use base64::{engine::general_purpose::STANDARD, Engine}; use std::io::Write;
    pr.all.store(files.len(), SeqCst); let html = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;");
    let tmp = to.with_extension("part"); let e = |x: std::io::Error| x.to_string(); let mut w = std::io::BufWriter::new(std::fs::File::create(&tmp).map_err(e)?);
    let r = (|| -> Result<(), String> {
        let (a, b) = include_str!("../assets/show.html").split_once("<!--PICTURES-->").ok_or("page")?;
        let opt = serde_json::json!({ "secs": o.secs, "names": o.names, "again": o.again, "walk": o.walk });
        let fill = |s: &str| s.replace("{TITLE}", &html(&o.title)).replace("{OPTIONS}", &opt.to_string());
        w.write_all(fill(a).as_bytes()).map_err(e)?;
        let mut n = 0;
        for f in files {
            if pr.stop.load(SeqCst) { return Err(crate::lang::t("Stopped").into()); }
            match small(f, o.side).and_then(|p| save::jpeg(&p, 88)) { Ok(j) => { n += 1; writeln!(w, "<figure><img alt=\"\" src=\"data:image/jpeg;base64,{}\"><figcaption>{}</figcaption></figure>", STANDARD.encode(j), html(&f.file_stem().unwrap_or_default().to_string_lossy())).map_err(e)?; } Err(x) => pr.errors.lock().unwrap().push(format!("{}: {x}", f.display())) }
            pr.done.fetch_add(1, SeqCst);
        }
        if n == 0 { return Err("no picture could be opened".into()); }
        for m in music { let d = std::fs::read(m).map_err(e)?; let k = match decode::ext(m).as_str() { "wav" => "wav", "flac" => "flac", "ogg" => "ogg", _ => "mpeg" }; writeln!(w, "<audio src=\"data:audio/{k};base64,{}\"></audio>", STANDARD.encode(d)).map_err(e)?; }
        w.write_all(fill(b).as_bytes()).map_err(e)?; w.flush().map_err(e)
    })();
    drop(w); if r.is_err() { let _ = std::fs::remove_file(&tmp); } r?; std::fs::rename(&tmp, to).map_err(e)
}

/// One moving GIF from several pictures. All are fitted into the size of the first.
pub fn make_gif(files: &[PathBuf], side: usize, ms: u32, pr: &Progress) -> Result<Vec<u8>, String> {
    use rayon::prelude::*; pr.all.store(files.len() * 2, SeqCst);
    let v: Vec<Pic> = files.par_iter().filter_map(|f| { let r = small(f, side); pr.done.fetch_add(1, SeqCst); r.map_err(|e| pr.errors.lock().unwrap().push(format!("{}: {e}", f.display()))).ok() }).collect();
    let Some(a) = v.first() else { return Err("no picture could be opened".into()) }; let (w, h) = (a.w, a.h); let mut b = vec![];
    { let mut g = image::codecs::gif::GifEncoder::new_with_speed(&mut b, 10); g.set_repeat(image::codecs::gif::Repeat::Infinite).map_err(|e| e.to_string())?;
      for p in &v { if pr.stop.load(SeqCst) { return Err(crate::lang::t("Stopped").into()); } let q = if (p.w, p.h) == (w, h) { p.clone() } else { let (a, b) = p.fit(w, h); let mut q = Pic::new(w, h, [0, 0, 0, 255]); crate::edit::paste(&mut q, &p.resized(a, b), ((w - a) / 2) as isize, ((h - b) / 2) as isize, 1.0); q }; let i = image::RgbaImage::from_raw(w as u32, h as u32, q.px).ok_or("size")?; g.encode_frame(image::Frame::from_parts(i, 0, 0, image::Delay::from_numer_denom_ms(ms, 1))).map_err(|e| e.to_string())?; pr.done.fetch_add(1, SeqCst); } }
    Ok(b)
}
/// One TIFF file with a page for every picture.
pub fn make_tiff(files: &[PathBuf], side: usize, pr: &Progress) -> Result<Vec<u8>, String> {
    pr.all.store(files.len(), SeqCst); let mut b = std::io::Cursor::new(vec![]); let mut n = 0;
    { let mut t = tiff::encoder::TiffEncoder::new(&mut b).map_err(|e| e.to_string())?.with_compression(tiff::encoder::Compression::Lzw).with_predictor(tiff::encoder::Predictor::Horizontal);
      for f in files { if pr.stop.load(SeqCst) { return Err(crate::lang::t("Stopped").into()); } match small(f, side) { Ok(p) => { let v: Vec<u8> = p.px.chunks_exact(4).flat_map(|c| [c[0], c[1], c[2]]).collect(); t.write_image::<tiff::encoder::colortype::RGB8>(p.w as u32, p.h as u32, &v).map_err(|e| e.to_string())?; n += 1; } Err(e) => pr.errors.lock().unwrap().push(format!("{}: {e}", f.display())) } pr.done.fetch_add(1, SeqCst); } }
    if n == 0 { return Err("no picture could be opened".into()); } Ok(b.into_inner())
}
/// The pages of a TIFF file.
pub fn tiff_pages(d: &[u8]) -> Result<Vec<Pic>, String> {
    use tiff::{decoder::{Decoder, DecodingResult as R}, ColorType as C}; let e = |x: tiff::TiffError| x.to_string();
    let mut t = Decoder::new(std::io::Cursor::new(d)).map_err(e)?; let mut v = vec![];
    loop {
        let (w, h) = t.dimensions().map_err(e)?; let c = t.colortype().map_err(e)?; let b: Vec<u8> = match t.read_image().map_err(e)? { R::U8(v) => v, R::U16(v) => v.into_iter().map(|x| (x >> 8) as u8).collect(), _ => return Err("this kind of TIFF page is not known".into()) };
        let n = match c { C::Gray(8 | 16) => 1, C::RGB(8 | 16) => 3, C::RGBA(8 | 16) => 4, _ => return Err("this kind of TIFF page is not known".into()) };
        if b.len() < w as usize * h as usize * n { return Err("the file is damaged".into()); }
        v.push(Pic { w: w as usize, h: h as usize, px: b.chunks_exact(n).take(w as usize * h as usize).flat_map(|c| match n { 1 => [c[0], c[0], c[0], 255], 3 => [c[0], c[1], c[2], 255], _ => [c[0], c[1], c[2], c[3]] }).collect() });
        if !t.more_images() || v.len() > 2000 { return Ok(v); } t.next_image().map_err(e)?;
    }
}
/// Saves every page or moving picture of a file as its own PNG file, in a folder beside it.
pub fn split(f: &Path, pr: &Progress) -> Result<(PathBuf, usize), String> {
    let v = if matches!(decode::ext(f).as_str(), "tif" | "tiff") { tiff_pages(&std::fs::read(f).map_err(|e| e.to_string())?)? } else { decode::open(f, 0, false)?.frames.into_iter().map(|x| x.0).collect() };
    if v.len() < 2 { return Err(crate::lang::t("This file has only one page.").into()); }
    let s = f.file_stem().unwrap_or_default().to_string_lossy().into_owned(); let d = save::free_name(&f.with_file_name(format!("{s} pages"))); std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    pr.all.store(v.len(), SeqCst); let o = save::SaveOpt { format: "png".into(), ..Default::default() };
    for (i, p) in v.iter().enumerate() { if pr.stop.load(SeqCst) { break; } save::write(p, &d.join(format!("{s} {:03}.png", i + 1)), &o, None)?; pr.done.fetch_add(1, SeqCst); }
    Ok((d, v.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dir(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("ppv-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
    fn pic(p: &Path, c: u8) { std::fs::write(p, save::jpeg(&Pic::new(64, 48, [c, 90, 30, 255]), 90).unwrap()).unwrap(); }
    #[test]
    fn card_is_copied_once() {
        let d = dir("card"); let c = d.join("card/DCIM/100"); std::fs::create_dir_all(&c).unwrap(); pic(&c.join("a.jpg"), 10); pic(&c.join("b.jpg"), 200); std::fs::write(c.join("film.mp4"), "x").unwrap(); std::fs::write(c.join("note.txt"), "x").unwrap();
        std::fs::create_dir_all(d.join("card/Holiday")).unwrap(); pic(&d.join("card/Holiday/x.jpg"), 5);
        let v = on_card(&d.join("card"), true); assert_eq!(v.len(), 3); assert_eq!(on_card(&d.join("card"), false).len(), 2);
        let o = Import { to: Some(d.join("new")), order: "{year}/{date}".into(), ..Default::default() }; let no = HashMap::new(); let go = |v: &[PathBuf], o: &Import, b: &HashMap<PathBuf, Label>| { let (n, s) = import(v, o, b, true, &Default::default()).unwrap(); (n.into_iter().map(|x| x.1).collect::<Vec<_>>(), s) };
        let (n, s) = go(&v, &o, &no); assert_eq!((n.len(), s), (3, 0)); assert!(n[0].exists()); assert_eq!(n[0].strip_prefix(d.join("new")).unwrap().components().count(), 3);
        let (n, s) = go(&v, &o, &no); assert_eq!((n.len(), s), (0, 3)); assert_eq!(on_card(&d.join("card"), true).len(), 3);
        // the same name with other contents must not be lost
        pic(&c.join("a.jpg"), 11); std::fs::write(c.join("a.jpg"), [std::fs::read(c.join("a.jpg")).unwrap(), vec![0]].concat()).unwrap(); let (n, s) = go(&v, &o, &no); assert_eq!((n.len(), s), (1, 2)); assert!(n[0].to_string_lossy().contains("a (2)"));
        // folders with the name of the bird; a folder with another name of the same bird is found again
        let o = Import { order: "{bird} - {trip}".into(), trip: "Đà Nẵng 12/2026".into(), ..o }; std::fs::create_dir_all(d.join("new/common kingfisher - Đà Nẵng 12-2026")).unwrap();
        let b: HashMap<PathBuf, Label> = [(v[0].clone(), Label { name: "Bồng chanh".into(), also: vec!["Common Kingfisher".into()], words: vec!["Bồng chanh".into()] }), (v[1].clone(), Label { name: "Sả đầu nâu".into(), ..Default::default() })].into();
        let (n, _) = go(&v, &o, &b); let f = |i: usize| n[i].parent().unwrap().file_name().unwrap().to_string_lossy().into_owned(); assert_eq!([f(0), f(1), f(2)], ["common kingfisher - Đà Nẵng 12-2026", "Sả đầu nâu - Đà Nẵng 12-2026", "Đà Nẵng 12-2026"].map(String::from)); assert_eq!(meta::read(&n[0]).words, ["Bồng chanh"]); assert!(meta::read(&v[0]).words.is_empty());
        let o = Import { order: "{bird}".into(), ..o }; for x in ["Kingfisher - Common Kingfisher young", "Kingfisher - Common Kingfisher"] { std::fs::create_dir_all(d.join("new").join(x)).unwrap(); } assert!(folder(&o, &v[0], 1, &dated(&v[0]), b.get(&v[0]), &mut HashMap::new()).ends_with("Kingfisher - Common Kingfisher"));
        let mut o = Import { order: "{year}/{bird}/{trip}".into(), trip: String::new(), ..o }; assert_eq!(folder(&o, &v[0], 1, &dated(&v[0]), None, &mut HashMap::new()).strip_prefix(d.join("new")).unwrap().components().count(), 1); o.raw = false; assert!(!o.wants(Path::new("a.NEF")) && o.wants(Path::new("a.jpg")) && o.wants(Path::new("a.MOV")));
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn pages_come_back() {
        let d = dir("pages"); let v: Vec<PathBuf> = (0..3).map(|i| { let p = d.join(format!("{i}.jpg")); pic(&p, i as u8 * 100); p }).collect();
        for (n, b) in [("x.tif", make_tiff(&v, 800, &Default::default()).unwrap()), ("x.gif", make_gif(&v, 800, 200, &Default::default()).unwrap())] { let f = d.join(n); std::fs::write(&f, b).unwrap(); let (o, k) = split(&f, &Default::default()).unwrap(); assert_eq!(k, 3, "{n}"); let q = decode::open(&o.join("x 003.png"), 0, false).unwrap().pic; assert_eq!((q.w, q.h), (64, 48)); assert!(q.at(20, 20)[0].abs_diff(200) < 12); }
        assert!(split(&v[0], &Default::default()).is_err());
        web_show(&v, &[], &Show { title: "A <b>".into(), ..Default::default() }, &d.join("s.html"), &Default::default()).unwrap(); let s = std::fs::read_to_string(d.join("s.html")).unwrap(); assert_eq!(s.matches("<figure>").count(), 3); assert!(s.contains("A &lt;b>") && !s.contains("{TITLE}") && !s.contains("{OPTIONS}"));
        assert!(small_copies(&v, 32, &d.join("m"), &Default::default()).unwrap() > 100);
        std::fs::remove_dir_all(d).unwrap();
    }
}
