//! Copy deep: a photo together with everything that belongs to it: RAW, JPEG, edited versions, stars, keywords, settings of editing programs.
use crate::{batch::Progress, decode, extra, meta};
use std::{collections::{HashMap, HashSet}, path::{Path, PathBuf}, sync::atomic::Ordering::SeqCst};

/// What a file is for the photo: 0 RAW, 1 the JPEG with the same name, 2 an edited or exported version, 3 stars, keywords and settings, 4 a film or sound.
pub const KINDS: usize = 5;
const NOTES: [&str; 17] = ["xmp", "acr", "pp3", "dop", "on1", "onphoto", "cos", "cop", "cot", "nksc", "arp", "rwl2", "vrd", "dr4", "aae", "thm", "gpx"];
const JUNK: [&str; 9] = ["lnk", "tmp", "part", "exe", "dll", "db", "ini", "crdownload", "bak"];
/// Folders that programs make for their settings.
const HELPERS: [&str; 6] = ["captureone", "nksc_param", ".nikon", "settings", "settings153", "sidecar"];
#[derive(Clone, Debug, PartialEq)]
pub struct Piece { pub from: PathBuf, pub kind: usize, /// the folder below the target
    pub sub: PathBuf }
/// A photo and its files. `unsure`: files with the same name that show another photo or cannot be checked.
#[derive(Clone, Debug, Default)]
pub struct Set { pub base: String, pub files: Vec<Piece>, pub unsure: Vec<PathBuf> }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fate { Copied, There, Failed }
#[derive(Clone, Debug)]
pub struct Done { pub from: PathBuf, pub to: PathBuf, pub kind: usize, pub fate: Fate, pub why: String }

fn stem(p: &Path) -> String { let mut s = p.file_name().unwrap_or_default().to_string_lossy().into_owned(); while let Some(i) = s.rfind('.').filter(|i| *i > 0) { let e = s[i + 1..].to_lowercase(); let known = decode::is_picture(Path::new(&format!("a.{e}"))) || NOTES.contains(&e.as_str()) || ["wav", "mov", "mp4"].contains(&e.as_str()); if known || i + 6 > s.len() && !e.is_empty() && e.chars().all(|c| c.is_ascii_alphanumeric()) && e.chars().any(|c| c.is_ascii_alphabetic()) { s.truncate(i); } else { break; } } s }
/// The name that the camera gave, inside a longer name: "500px_BIR4375" and "_BIR4375JPEG 12" are both "_BIR4375".
pub fn camera_name(s: &str) -> Option<&str> {
    let b = s.as_bytes(); if b.len() < 8 { return None; }
    (0..=b.len() - 8).find(|&i| { let w = &b[i..i + 8]; (w[0].is_ascii_uppercase() || w[0] == b'_') && w[1..4].iter().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == b'_') && w[4..].iter().all(u8::is_ascii_digit) && b.get(i + 8).is_none_or(|c| !c.is_ascii_digit()) && (i == 0 || w[0] == b'_' || !b[i - 1].is_ascii_alphanumeric()) && w[..4].iter().filter(|c| !c.is_ascii_digit()).count() >= 1 }).map(|i| &s[i..i + 8])
}
/// Is `long` the name `short` with something added by a program or a person, like "Lake-Edit" or "Lake_web"? "Lake 2" is another photo.
fn grown(short: &str, long: &str) -> bool { short.chars().count() > 2 && long.strip_prefix(short).is_some_and(|r| r.starts_with(['-', '_', ' ', '(', '.', '+']) && r.chars().any(char::is_alphabetic)) }
fn related(a: &str, b: &str) -> bool { if a.eq_ignore_ascii_case(b) { return true; } match (camera_name(a), camera_name(b)) { (Some(x), Some(y)) => x == y, (None, None) => { let (a, b) = (a.to_lowercase(), b.to_lowercase()); grown(&a, &b) || grown(&b, &a) } _ => false } }
fn is_note(p: &Path) -> bool { NOTES.contains(&decode::ext(p).as_str()) }
fn kind(p: &Path, base: &str) -> usize { if is_note(p) { 3 } else if decode::is_raw(p) { 0 } else if decode::is_jpeg(p) && stem(p).eq_ignore_ascii_case(base) { 1 } else if decode::is_picture(p) || ["psb", "afphoto", "xcf", "kra", "cpt", "psd"].contains(&decode::ext(p).as_str()) { 2 } else { 4 } }
/// All files below a folder, at most `deep` folders down.
fn walk(d: &Path, deep: usize, stop: &dyn Fn() -> bool, out: &mut Vec<PathBuf>) {
    let mut todo = vec![(d.to_path_buf(), 0)];
    while let Some((d, n)) = todo.pop() { if stop() || out.len() > 400_000 { return; } let Ok(r) = std::fs::read_dir(&d) else { continue }; for e in r.flatten() { let Ok(k) = e.file_type() else { continue }; let name = e.file_name(); let s = name.to_string_lossy(); if s.starts_with('$') || s == "System Volume Information" { continue; } if k.is_dir() { if n < deep { todo.push((e.path(), n + 1)); } } else if k.is_file() && !s.starts_with("._") && !JUNK.contains(&decode::ext(&e.path()).as_str()) { out.push(e.path()); } } }
}
/// Finds what belongs to the photos. `near`: also in the folders beside theirs, where the moment of the photo has to be the same.
pub fn find(photos: &[PathBuf], near: bool, pr: &Progress) -> Vec<Set> {
    let stop = || pr.stop.load(SeqCst); pr.all.store(photos.len(), SeqCst);
    let mut homes: Vec<PathBuf> = photos.iter().filter_map(|p| p.parent().map(Path::to_path_buf)).collect(); homes.sort(); homes.dedup();
    let mut all = vec![]; let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut roots = homes.clone(); if near { for h in &homes { if let Some(u) = h.parent().filter(|u| u.parent().is_some() && !crate::sys::is_drive(u)) { roots.push(u.to_path_buf()); } } } roots.sort(); roots.dedup();
    // a folder inside another one of the list is read only once
    let mut top: Vec<PathBuf> = vec![]; for r in roots { if !top.iter().any(|t| r.starts_with(t)) { top.push(r); } }
    for r in &top { walk(r, 5, &stop, &mut all); } all.retain(|p| seen.insert(p.clone())); all.sort();
    // files by the name of the camera; names that people gave are compared one by one inside their folder
    let mut by: HashMap<String, Vec<usize>> = HashMap::new(); let stems: Vec<String> = all.iter().map(|p| stem(p)).collect(); for (i, s) in stems.iter().enumerate() { by.entry(camera_name(s).map(str::to_string).unwrap_or_else(|| "?".into())).or_default().push(i); }
    let mut dates: HashMap<PathBuf, i64> = HashMap::new(); let mut date = |p: &Path| -> i64 { *dates.entry(p.to_path_buf()).or_insert_with(|| if decode::is_picture(p) { meta::read(p).taken } else { 0 }) };
    let mut out: Vec<Set> = vec![]; let mut used: HashSet<PathBuf> = HashSet::new();
    for p in photos {
        if stop() { break; } pr.done.fetch_add(1, SeqCst); if used.contains(p) { continue; }
        let home = p.parent().unwrap_or(Path::new("")).to_path_buf(); let s = stem(p); let cam = camera_name(&s); let list = by.get(cam.unwrap_or("?")).cloned().unwrap_or_default(); let mates: Vec<usize> = list.into_iter().filter(|i| related(&s, &stems[*i])).collect();
        // the shortest name in the folder is the photo itself, the others are made from it
        let base = cam.map(str::to_string).unwrap_or_else(|| mates.iter().filter(|i| all[**i].parent() == Some(&home)).map(|i| stems[*i].clone()).min_by_key(|s| s.chars().count()).unwrap_or(s.clone()));
        let mates: Vec<usize> = if cam.is_some() { mates } else { by.get("?").cloned().unwrap_or_default().into_iter().filter(|i| related(&base, &stems[*i])).collect() };
        let mut when = date(p); if when == 0 { when = mates.iter().filter(|i| all[**i].parent() == Some(&home)).map(|i| date(&all[*i])).find(|t| *t != 0).unwrap_or(0); }
        let mut set = Set { base: base.clone(), ..Default::default() }; let mut dirs: Vec<PathBuf> = vec![home.clone()]; let mut have: Vec<(String, u64)> = vec![];
        let mut order = mates.clone(); order.sort_by_key(|i| (all[*i].parent() != Some(&home), !all[*i].starts_with(&home), all[*i].clone()));
        let sub = |f: &Path| -> PathBuf { let d = f.parent().unwrap_or(Path::new("")); d.strip_prefix(&home).map(Path::to_path_buf).unwrap_or_else(|_| dirs_name(d)) };
        for i in order.iter().filter(|i| !is_note(&all[**i])) {
            let f = &all[*i]; let d = f.parent().unwrap_or(Path::new("")).to_path_buf(); let t = if f == p { when } else { date(f) }; let same = when != 0 && t == when; let other = when != 0 && t != 0 && (t - when).abs() > 1;
            let ok = f == p || (!other && f.starts_with(&home)) || same; if !ok { set.unsure.push(f.clone()); continue; }
            // the same file in two folders is copied once
            let id = (f.file_name().unwrap_or_default().to_string_lossy().to_lowercase(), std::fs::metadata(f).map(|m| m.len()).unwrap_or(0)); if f != p && have.contains(&id) { continue; } have.push(id);
            if !dirs.contains(&d) { dirs.push(d.clone()); } set.files.push(Piece { from: f.clone(), kind: kind(f, &base), sub: sub(f) });
        }
        // stars, keywords and settings lie beside the photo or in a folder that the program made there
        for i in order.iter().filter(|i| is_note(&all[**i])) { let f = &all[*i]; let d = f.parent().unwrap_or(Path::new("")); let helper = dirs.iter().any(|x| d.strip_prefix(x).is_ok_and(|r| r.components().next().is_some_and(|c| HELPERS.contains(&c.as_os_str().to_string_lossy().to_lowercase().as_str())))); let name = f.file_name().unwrap_or_default(); if (dirs.iter().any(|x| x == d) || helper) && !set.files.iter().any(|x| x.from.file_name() == Some(name) && sub(f) == x.sub) { set.files.push(Piece { from: f.clone(), kind: 3, sub: sub(f) }); } }
        // files of the neighbours go beside the photo when their name is free
        for i in 0..set.files.len() { if set.files[i].from.starts_with(&home) { continue; } let n = set.files[i].from.file_name().map(|n| n.to_os_string()); if !set.files.iter().enumerate().any(|(k, x)| k != i && x.sub.as_os_str().is_empty() && x.from.file_name().map(|n| n.to_os_string()) == n) { set.files[i].sub = PathBuf::new(); } }
        for f in &set.files { used.insert(f.from.clone()); } set.files.sort_by(|a, b| (a.kind, &a.from).cmp(&(b.kind, &b.from))); out.push(set);
    }
    out
}
fn dirs_name(d: &Path) -> PathBuf { d.file_name().map(PathBuf::from).unwrap_or_default() }
fn alike(a: &Path, b: &Path) -> bool { let (Ok(x), Ok(y)) = (std::fs::metadata(a), std::fs::metadata(b)) else { return false }; if x.len() != y.len() { return false; } if x.len() > 3_000_000 { return head(a) == head(b); } std::fs::read(a).ok() == std::fs::read(b).ok() }
fn head(p: &Path) -> Option<Vec<u8>> { use std::io::Read; let mut v = vec![]; std::fs::File::open(p).ok()?.take(1_000_000).read_to_end(&mut v).ok()?; Some(v) }
/// The name in the target folder; all files of a photo get the same number when another photo with this name is already there.
fn target(d: &Path, x: &Piece, base: &str, n: usize) -> PathBuf { let name = x.from.file_name().unwrap_or_default().to_string_lossy().into_owned(); let name = if n < 2 { name } else { match name.to_lowercase().find(&base.to_lowercase()) { Some(i) if name.is_char_boundary(i + base.len()) => format!("{} ({n}){}", &name[..i + base.len()], &name[i + base.len()..]), _ => format!("{n} {name}") } }; d.join(&x.sub).join(name) }
/// Copies the sets. Nothing is ever replaced: files that are already there with the same contents are only reported.
pub fn copy(sets: &[Set], kinds: [bool; KINDS], d: &Path, pr: &Progress) -> Vec<Done> {
    let mut out = vec![]; pr.done.store(0, SeqCst); pr.all.store(sets.iter().map(|s| s.files.iter().filter(|f| kinds[f.kind]).count()).sum(), SeqCst);
    for s in sets {
        let l: Vec<&Piece> = s.files.iter().filter(|f| kinds[f.kind]).collect(); let n = (1..500).find(|n| l.iter().all(|x| { let t = target(d, x, &s.base, *n); !t.exists() || alike(&x.from, &t) })).unwrap_or(500);
        for x in l {
            if pr.stop.load(SeqCst) { return out; } let to = target(d, x, &s.base, n); *pr.note.lock().unwrap() = to.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let (fate, why) = if to.exists() { (Fate::There, String::new()) } else { match extra::copy_file(&x.from, &to) { Ok(()) => (Fate::Copied, String::new()), Err(e) => (Fate::Failed, e) } };
            out.push(Done { from: x.from.clone(), to, kind: x.kind, fate, why }); pr.done.fetch_add(1, SeqCst);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_belong_together() {
        for (a, b) in [("500px_BIR4375", "_BIR4375"), ("_BIR0181JPEG 12", "_BIR0181"), ("_BIR1477_Jpeg12_1", "_BIR1477"), ("DSC_7001-Edit", "DSC_7001"), ("DSC04567_DxO", "DSC04567"), ("Lake-Edit", "Lake"), ("IMG_2001 (web)", "IMG_2001")] { assert!(related(a, b) && related(b, a), "{a} {b}"); }
        for (a, b) in [("_BIR4375", "_BIR4376"), ("Lake", "Lake 2"), ("Lake", "Lakeside"), ("DSC_7001", "DSC_70011"), ("_ANI0324", "_BIR0324")] { assert!(!related(a, b), "{a} {b}"); }
        assert_eq!(stem(Path::new("_BIR0001.NEF.xmp")), "_BIR0001"); assert_eq!(stem(Path::new("Mr. Lake.jpg")), "Mr. Lake");
    }
    #[test]
    fn a_photo_takes_its_files_along() {
        let d = std::env::temp_dir().join(format!("ppv-deep-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); let w = |p: &str, t: &str| { let p = d.join(p); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, t).unwrap(); };
        for (p, t) in [("in/Bird/_BIR0001.NEF", "raw"), ("in/Bird/_BIR0001.xmp", "stars"), ("in/Bird/_BIR0001.acr", "mask"), ("in/Bird/_BIR0001JPEG 12.jpg", "small"), ("in/Bird/500px_BIR0001.jpg", "web"), ("in/Bird/_BIR0002.NEF", "no"), ("in/Bird/Edited/_BIR0001-Edit.psd", "psd"), ("in/Bird/CaptureOne/Settings/_BIR0001.NEF.cos", "c1"), ("in/Other/_BIR0001.NEF", "another photo"), ("in/Other/_BIR0001.xmp", "its stars"), ("out/_BIR0001.NEF", "older photo")] { w(p, t); }
        // the work can begin with any file of the photo
        for first in ["in/Bird/_BIR0001.NEF", "in/Bird/500px_BIR0001.jpg"] { let s = find(&[d.join(first)], true, &Default::default()); assert_eq!(s.len(), 1); assert_eq!(s[0].files.len(), 7, "{:?}", s[0].files); assert_eq!(s[0].unsure, [d.join("in/Other/_BIR0001.NEF")]); assert_eq!(s[0].files.iter().map(|f| f.kind).collect::<Vec<_>>(), [0, 2, 2, 2, 3, 3, 3]); }
        let s = find(&[d.join("in/Bird/_BIR0001.NEF"), d.join("in/Bird/_BIR0001JPEG 12.jpg")], false, &Default::default()); assert_eq!(s.len(), 1);
        // the number is the same for all files, and the older photo stays
        let r = copy(&s, [true; KINDS], &d.join("out"), &Default::default()); assert!(r.iter().all(|x| x.fate == Fate::Copied), "{r:?}"); for f in ["_BIR0001 (2).NEF", "_BIR0001 (2).xmp", "_BIR0001 (2).acr", "_BIR0001 (2)JPEG 12.jpg", "500px_BIR0001 (2).jpg", "Edited/_BIR0001 (2)-Edit.psd", "CaptureOne/Settings/_BIR0001 (2).NEF.cos"] { assert!(d.join("out").join(f).is_file(), "{f}"); }
        assert_eq!(std::fs::read(d.join("out/_BIR0001.NEF")).unwrap(), b"older photo"); let r = copy(&s, [true; KINDS], &d.join("out"), &Default::default()); assert!(r.iter().all(|x| x.fate == Fate::There));
        let r = copy(&s, [true, false, false, false, false], &d.join("out2"), &Default::default()); assert_eq!(r.len(), 1); std::fs::remove_dir_all(d).unwrap();
    }
}
