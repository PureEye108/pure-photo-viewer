//! Many files at once: convert, change, rename. And pages made of many pictures: contact sheet, strip, PDF.
use crate::{decode::{self, Pic}, edit, meta, save::{self, SaveOpt}};
use rayon::prelude::*;
use std::{collections::HashSet, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, AtomicUsize, Ordering::*}, Mutex}};

#[derive(Default)]
pub struct Progress { pub done: AtomicUsize, pub all: AtomicUsize, pub stop: AtomicBool, pub errors: Mutex<Vec<String>>, pub note: Mutex<String> }

#[derive(Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Size { Keep, LongSide, Width, Height, Percent }

#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Job {
    pub save: SaveOpt, pub folder: Option<PathBuf>, /// name pattern, see `new_name`
    pub name: String, pub start: usize,
    pub size: Size, pub amount: usize, pub enlarge: bool,
    pub turn: u8, /// width:height, 0 = keep the shape
    pub shape: (u32, u32),
    pub adjust: edit::Adjust, pub auto: bool, pub sharpen: f32, pub effect: Option<edit::Effect>,
    pub mark_text: String, pub mark_picture: Option<PathBuf>, pub mark_pos: usize, pub mark_size: f32, pub mark_opacity: f32, pub mark_color: [u8; 3],
    pub frame: f32, pub frame_color: [u8; 3],
    pub develop: bool, pub overwrite: bool,
}
impl Default for Job { fn default() -> Self { Job { save: SaveOpt::default(), folder: None, name: "{name}".into(), start: 1, size: Size::Keep, amount: 2048, enlarge: false, turn: 1, shape: (0, 0), adjust: Default::default(), auto: false, sharpen: 0.0, effect: None, mark_text: String::new(), mark_picture: None, mark_pos: 8, mark_size: 4.0, mark_opacity: 0.7, mark_color: [255; 3], frame: 0.0, frame_color: [255; 3], develop: false, overwrite: false } } }

/// Fills a name pattern: {name} {n} {nnn} {date} {time} {year} {month} {day} {camera} {w} {h} {stars}
pub fn new_name(pat: &str, p: &Path, n: usize, i: &meta::Info) -> String {
    let d = meta::date_parts(i.taken);
    let mut o = String::new(); let mut r = pat;
    while let Some(a) = r.find('{') {
        o += &r[..a]; let t = &r[a..]; let Some(b) = t.find('}') else { r = t; break };
        let k = &t[1..b];
        match k {
            "name" => o += &p.file_stem().unwrap_or_default().to_string_lossy(),
            "date" => o += &format!("{:04}-{:02}-{:02}", d[0], d[1], d[2]),
            "time" => o += &format!("{:02}-{:02}-{:02}", d[3], d[4], d[5]),
            "year" => o += &format!("{:04}", d[0]), "month" => o += &format!("{:02}", d[1]), "day" => o += &format!("{:02}", d[2]),
            "camera" => o += &i.model, "w" => o += &i.w.to_string(), "h" => o += &i.h.to_string(), "stars" => o += &i.rating.max(0).to_string(),
            x if !x.is_empty() && x.chars().all(|c| c == 'n') => o += &format!("{n:0w$}", w = x.len()),
            _ => o += &t[..=b],
        }
        r = &t[b + 1..];
    }
    o += r;
    // characters that Windows does not allow in names
    let o: String = o.chars().map(|c| if "<>:\"/\\|?*".contains(c) || c.is_control() { '-' } else { c }).collect();
    let o = o.trim().trim_end_matches('.').to_string();
    if o.is_empty() { "picture".into() } else { o }
}

fn change(mut p: Pic, j: &Job, mark: Option<&Pic>) -> Pic {
    p = p.oriented(j.turn);
    if j.shape.0 > 0 && j.shape.1 > 0 { // cut to a shape around the middle, turned to suit the picture
        let (a, b) = if (p.w > p.h) == (j.shape.0 > j.shape.1) { j.shape } else { (j.shape.1, j.shape.0) };
        let k = (p.w as f64 / a as f64).min(p.h as f64 / b as f64);
        let (w, h) = ((a as f64 * k) as usize, (b as f64 * k) as usize);
        p = edit::crop(&p, (p.w - w.min(p.w)) / 2, (p.h - h.min(p.h)) / 2, w, h);
    }
    let k = match j.size { Size::Keep => 1.0, Size::LongSide => j.amount as f64 / p.w.max(p.h) as f64, Size::Width => j.amount as f64 / p.w as f64, Size::Height => j.amount as f64 / p.h as f64, Size::Percent => j.amount as f64 / 100.0 };
    let k = if j.enlarge { k } else { k.min(1.0) };
    if k != 1.0 { let f = |v: usize| ((v as f64 * k).round() as usize).clamp(1, 30000); p = p.resized(f(p.w), f(p.h)); }
    if j.auto { p = edit::auto(&p, false); }
    p = edit::adjust(&p, &j.adjust);
    if let Some(e) = j.effect { p = edit::effect(&p, e, 0.8); }
    if j.sharpen > 0.0 { p = edit::sharpen(&p, j.sharpen, 0.9); }
    let long = p.w.max(p.h) as f32; let margin = (long * 0.02) as usize;
    if !j.mark_text.trim().is_empty() { let t = edit::text(&j.mark_text, long * j.mark_size / 100.0, [j.mark_color[0], j.mark_color[1], j.mark_color[2], 255], true, true); let (x, y) = edit::place(&p, &t, j.mark_pos, margin); edit::paste(&mut p, &t, x, y, j.mark_opacity); }
    if let Some(m) = mark { let w = (long * j.mark_size / 100.0 * 4.0) as usize; let m = m.resized(w.max(1), (w * m.h / m.w.max(1)).max(1)); let (x, y) = edit::place(&p, &m, j.mark_pos, margin); edit::paste(&mut p, &m, x, y, j.mark_opacity); }
    if j.frame > 0.0 { p = edit::frame(&p, (long * j.frame / 100.0) as usize, [j.frame_color[0], j.frame_color[1], j.frame_color[2], 255], false, false); }
    p
}

/// Converts all files. Originals stay as they are, unless `overwrite` is on and name and place are the same.
pub fn convert(files: &[PathBuf], j: &Job, pr: &Progress) -> Vec<PathBuf> {
    pr.all.store(files.len(), SeqCst);
    let mark = j.mark_picture.as_ref().and_then(|m| match decode::open(m, 0, false) { Ok(s) => Some(s.pic), Err(e) => { pr.errors.lock().unwrap().push(format!("{}: {e}", m.display())); None } });
    // names are decided first, so that two files never get the same one
    let mut used = HashSet::new();
    let plan: Vec<(PathBuf, PathBuf)> = files.iter().enumerate().map(|(n, f)| {
        let i = if j.name.contains('{') && j.name != "{name}" { meta::read(f) } else { Default::default() };
        let dir = j.folder.clone().unwrap_or_else(|| f.parent().unwrap_or(Path::new(".")).to_path_buf());
        let base = new_name(&j.name, f, n + j.start, &i);
        let mut t = dir.join(format!("{base}.{}", j.save.format)); let mut k = 2;
        while used.contains(&t.to_string_lossy().to_lowercase()) || (!j.overwrite && t.exists()) { t = dir.join(format!("{base} ({k}).{}", j.save.format)); k += 1; }
        used.insert(t.to_string_lossy().to_lowercase());
        (f.clone(), t)
    }).collect();
    // few at a time: large pictures need much memory
    let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).clamp(1, 4);
    let next = AtomicUsize::new(0); let out = Mutex::new(vec![]);
    std::thread::scope(|s| for _ in 0..n { s.spawn(|| loop {
        let i = next.fetch_add(1, SeqCst); if i >= plan.len() || pr.stop.load(SeqCst) { break; }
        let (f, t) = &plan[i];
        *pr.note.lock().unwrap() = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
        // a small result does not need all pixels of the original
        let want = if j.size == Size::LongSide && j.shape.0 == 0 { j.amount } else { 0 };
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| decode::open(f, want, j.develop).and_then(|s| { if let Some(d) = t.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; } save::write(&change(s.pic, j, mark.as_ref()), t, &j.save, Some(f)) }))).unwrap_or_else(|_| Err("not enough memory".into()));
        match r { Ok(()) => out.lock().unwrap().push((i, t.clone())), Err(e) => pr.errors.lock().unwrap().push(format!("{}: {e}", f.display())) }
        pr.done.fetch_add(1, SeqCst);
    }); });
    let mut v = out.into_inner().unwrap(); v.sort(); v.into_iter().map(|x| x.1).collect()
}

/// Old and new names for renaming. `find` is replaced by `with`; case: 0 keep, 1 small, 2 CAPITAL.
pub fn rename_plan(files: &[PathBuf], pat: &str, start: usize, find: &str, with: &str, case: u8) -> Vec<(PathBuf, PathBuf)> {
    let info: Vec<_> = if pat == "{name}" { vec![Default::default(); files.len()] } else { files.par_iter().map(|f| meta::read(f)).collect() };
    files.iter().enumerate().map(|(n, f)| {
        let mut s = new_name(pat, f, start + n, &info[n]);
        if !find.is_empty() { s = s.replace(find, with); }
        let e = f.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
        let s = match case { 1 => format!("{s}{e}").to_lowercase(), 2 => format!("{}{e}", s.to_uppercase()), _ => format!("{s}{e}") };
        (f.clone(), f.with_file_name(s))
    }).collect()
}
/// Files whose new name is used twice or belongs to another file.
pub fn clashes(plan: &[(PathBuf, PathBuf)]) -> HashSet<usize> {
    let low = |p: &Path| p.to_string_lossy().to_lowercase();
    let old: HashSet<String> = plan.iter().map(|x| low(&x.0)).collect();
    let mut n = std::collections::HashMap::new(); for x in plan { *n.entry(low(&x.1)).or_insert(0) += 1; }
    plan.iter().enumerate().filter(|(_, x)| n[&low(&x.1)] > 1 || (low(&x.0) != low(&x.1) && x.1.exists() && !old.contains(&low(&x.1)))).map(|x| x.0).collect()
}
/// Renames all files in two steps, so that names can be swapped. Files with ratings (.xmp) go along.
pub fn rename(plan: &[(PathBuf, PathBuf)]) -> Result<usize, String> {
    if !clashes(plan).is_empty() { return Err("two files would get the same name".into()); }
    let mut all: Vec<(PathBuf, PathBuf)> = vec![];
    for (a, b) in plan.iter().filter(|x| x.0 != x.1) {
        all.push((a.clone(), b.clone()));
        for (s, t) in meta::sidecars(a).into_iter().zip(meta::sidecars(b)) { if s.exists() && !all.iter().any(|x| x.0 == s) && (!t.exists() || plan.iter().any(|x| meta::sidecars(&x.0).contains(&t))) { all.push((s, t)); } }
    }
    let tmp = |i: usize, p: &Path| p.with_file_name(format!(".ppv-move-{}-{i}", std::process::id()));
    let undo = |n: usize| for (i, (a, _)) in all[..n].iter().enumerate() { let _ = std::fs::rename(tmp(i, a), a); };
    for (i, (a, _)) in all.iter().enumerate() { if let Err(e) = std::fs::rename(a, tmp(i, a)) { undo(i); return Err(format!("{}: {e}", a.display())); } }
    let mut bad = vec![];
    for (i, (a, b)) in all.iter().enumerate() { if let Err(e) = std::fs::rename(tmp(i, a), b) { let _ = std::fs::rename(tmp(i, a), a); bad.push(format!("{}: {e}", a.display())); } }
    if bad.is_empty() { Ok(plan.iter().filter(|x| x.0 != x.1).count()) } else { Err(bad.join("\n")) }
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Sheet { pub cols: usize, pub rows: usize, pub w: usize, pub h: usize, pub gap: usize, pub back: [u8; 3], pub names: bool, pub info: bool, pub title: String, pub shadow: bool }
impl Default for Sheet { fn default() -> Self { Sheet { cols: 5, rows: 6, w: 2480, h: 3508, gap: 40, back: [255; 3], names: true, info: false, title: String::new(), shadow: false } } }

/// Contact sheets: many small pictures on each page.
pub fn sheets(files: &[PathBuf], s: &Sheet, pr: &Progress) -> Vec<Pic> {
    pr.all.store(files.len(), SeqCst);
    let ink = if decode::luma(&s.back) > 128 { [30, 30, 30, 255] } else { [235, 235, 235, 255] };
    let (cols, rows) = (s.cols.clamp(1, 30), s.rows.clamp(1, 30));
    let top = if s.title.is_empty() { s.gap } else { s.gap * 2 + s.w / 40 };
    let line = (s.w / cols / 16).clamp(12, 48);
    let under = line * 3 / 2 * (s.names as usize + s.info as usize);
    let cw = (s.w - s.gap.min(s.w / 4) * 2) / cols; let ch = s.h.saturating_sub(top + s.gap) / rows;
    files.chunks(cols * rows).map(|part| {
        let mut page = Pic::new(s.w, s.h, [s.back[0], s.back[1], s.back[2], 255]);
        if !s.title.is_empty() { let t = edit::text(&s.title, s.w as f32 / 40.0, ink, true, false); edit::paste(&mut page, &t, (s.w as isize - t.w as isize) / 2, s.gap as isize, 1.0); }
        let (bw, bh) = (cw.saturating_sub(s.gap / 2).max(8), ch.saturating_sub(s.gap / 2 + under).max(8));
        let small: Vec<_> = part.par_iter().map(|f| { if pr.stop.load(SeqCst) { return None; } let r = decode::open(f, bw.max(bh), false).map(|x| { let (w, h) = x.pic.fit(bw, bh); x.pic.resized(w, h) }); pr.done.fetch_add(1, SeqCst); if let Err(e) = &r { pr.errors.lock().unwrap().push(format!("{}: {e}", f.display())); } r.ok() }).collect();
        for (i, (f, p)) in part.iter().zip(small).enumerate() {
            let (x, y) = (s.gap.min(s.w / 4) + i % cols * cw, top + i / cols * ch);
            if let Some(p) = p {
                let (px, py) = ((x + (cw - p.w.min(cw)) / 2) as isize, (y + (bh - p.h.min(bh)) / 2) as isize);
                if s.shadow { let d = Pic::new(p.w, p.h, [0, 0, 0, 255]); let o = (s.gap / 8).max(2) as isize; for k in 1..=3 { edit::paste(&mut page, &d, px + o * k / 3, py + o * k / 3, 0.18); } }
                edit::paste(&mut page, &p, px, py, 1.0);
            }
            let mut ty = y + bh + line / 4;
            let mut say = |t: String| { let mut t = t; let mut q = edit::text(&t, line as f32, ink, false, false); while q.w > cw && t.chars().count() > 4 { t = t.chars().take(t.chars().count() * cw / q.w.max(1)).collect::<String>(); t.pop(); t.push('…'); q = edit::text(&t, line as f32, ink, false, false); } edit::paste(&mut page, &q, (x + (cw.saturating_sub(q.w)) / 2) as isize, ty as isize, 1.0); ty += line * 3 / 2; };
            if s.names { say(f.file_name().unwrap_or_default().to_string_lossy().into_owned()); }
            if s.info { say(meta::line(&meta::read(f))); }
        }
        page
    }).collect()
}
/// Joins pictures side by side or one below the other.
pub fn strip(files: &[PathBuf], down: bool, side: usize, gap: usize, back: [u8; 3], pr: &Progress) -> Result<Pic, String> {
    pr.all.store(files.len(), SeqCst);
    let v: Vec<Pic> = files.iter().filter_map(|f| { let r = decode::open(f, 0, false); pr.done.fetch_add(1, SeqCst); r.map_err(|e| pr.errors.lock().unwrap().push(format!("{}: {e}", f.display()))).ok() }).map(|s| { let p = s.pic; if down { p.resized(side, (p.h * side / p.w).max(1)) } else { p.resized((p.w * side / p.h).max(1), side) } }).collect();
    if v.is_empty() { return Err("no picture could be opened".into()); }
    let len = v.iter().map(|p| if down { p.h } else { p.w }).sum::<usize>() + gap * (v.len() + 1);
    if len > 60000 { return Err("the strip would be too long, choose a smaller size".into()); }
    let mut o = if down { Pic::new(side + gap * 2, len, [back[0], back[1], back[2], 255]) } else { Pic::new(len, side + gap * 2, [back[0], back[1], back[2], 255]) };
    let mut a = gap; for p in &v { if down { edit::paste(&mut o, p, gap as isize, a as isize, 1.0); a += p.h + gap; } else { edit::paste(&mut o, p, a as isize, gap as isize, 1.0); a += p.w + gap; } }
    Ok(o)
}
/// One PDF with a picture on every page (A4 with a margin, or pages as large as the pictures).
pub fn book(files: &[PathBuf], a4: bool, side: usize, quality: u8, pr: &Progress) -> Result<Vec<u8>, String> { made_book(files, a4.then_some((595.3, 841.9, 24.0)), side, quality, pr) }
/// The same on other paper: width, height and margin in points.
pub fn book_on(files: &[PathBuf], paper: (f32, f32, f32), side: usize, quality: u8, pr: &Progress) -> Result<Vec<u8>, String> { made_book(files, Some(paper), side, quality, pr) }
fn made_book(files: &[PathBuf], paper: Option<(f32, f32, f32)>, side: usize, quality: u8, pr: &Progress) -> Result<Vec<u8>, String> {
    pr.all.store(files.len(), SeqCst);
    let v: Vec<_> = files.par_iter().filter_map(|f| { if pr.stop.load(SeqCst) { return None; } let r = decode::open(f, side, false).and_then(|s| { let (w, h) = s.pic.fit(side, side); Ok((save::jpeg(&s.pic.resized(w, h), quality)?, w, h)) }); pr.done.fetch_add(1, SeqCst); r.map_err(|e| pr.errors.lock().unwrap().push(format!("{}: {e}", f.display()))).ok() }).collect();
    if v.is_empty() { return Err("no picture could be opened".into()); }
    save::pdf(&v, paper)
}
/// Number that describes how a picture looks; similar pictures have similar numbers.
pub fn look(p: &Pic) -> u64 { let q = p.resized_with(9, 8, fast_image_resize::FilterType::Box); let mut h = 0; for y in 0..8 { for x in 0..8 { h = h << 1 | (luma16(&q, x, y) > luma16(&q, x + 1, y)) as u64; } } h }
fn luma16(p: &Pic, x: usize, y: usize) -> u32 { let c = p.at(x, y); c[0] as u32 * 54 + c[1] as u32 * 183 + c[2] as u32 * 19 }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names() {
        let i = meta::Info { taken: meta::parse_date("2026:04:26 09:08:07").unwrap(), model: "Z 9".into(), rating: 4, ..Default::default() };
        assert_eq!(new_name("{date} {name} {nnn} {camera}?", Path::new("/a/chim én.NEF"), 7, &i), "2026-04-26 chim én 007 Z 9-");
        assert_eq!(new_name("{odd}{", Path::new("a.jpg"), 1, &i), "{odd}{");
        assert_eq!(new_name(" . ", Path::new("a.jpg"), 1, &i), "picture");
    }
    #[test]
    fn swap_names() {
        let d = std::env::temp_dir().join(format!("ppv-ren-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap();
        for n in ["a.nef", "b.nef", "c.nef"] { std::fs::write(d.join(n), n).unwrap(); } std::fs::write(d.join("a.xmp"), "xa").unwrap();
        let p = |n: &str| d.join(n);
        assert_eq!(rename(&[(p("a.nef"), p("b.nef")), (p("b.nef"), p("a.nef"))]).unwrap(), 2);
        assert_eq!(std::fs::read_to_string(p("b.nef")).unwrap(), "a.nef"); assert_eq!(std::fs::read_to_string(p("b.xmp")).unwrap(), "xa"); assert!(!p("a.xmp").exists());
        assert!(rename(&[(p("a.nef"), p("c.nef"))]).is_err()); assert!(p("a.nef").exists());
        std::fs::remove_dir_all(d).unwrap();
    }
}
