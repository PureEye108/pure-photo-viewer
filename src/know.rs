//! Recognizes what is in the pictures: the names of birds, the faces of people, and pictures that look alike. Everything runs on this computer.
use crate::{decode::{self, Pic}, focus, save, subject::{self, half, Kind}};
use std::{collections::HashMap, path::{Path, PathBuf}, sync::{Arc, Mutex, OnceLock}};
use tract_onnx::{pb::tensor_proto::DataType as T, prelude::*};

pub type Net = Arc<TypedRunnableModel>;
/// Loads a network. Its numbers are stored with 16 bits to save space and are widened here.
pub fn load(d: &[u8], shape: [usize; 4]) -> Option<Net> {
    let make = || -> TractResult<Net> {
        let o = tract_onnx::onnx(); let mut p = o.proto_model_for_read(&mut std::io::Cursor::new(d))?;
        // the sizes noted in the file are for one input size only
        if let Some(g) = &mut p.graph { g.value_info.clear(); for o in &mut g.output { o.r#type = None; } for t in &mut g.initializer { if t.data_type == T::Float16 as i32 { t.raw_data = t.raw_data.chunks_exact(2).flat_map(|b| half(u16::from_le_bytes([b[0], b[1]])).to_le_bytes()).collect(); t.data_type = T::Float as i32; } } }
        o.model_for_proto_model(&p)?.with_input_fact(0, f32::fact(shape).into())?.into_optimized()?.into_runnable()
    };
    match std::panic::catch_unwind(make) { Ok(Ok(m)) => Some(m), Ok(Err(e)) => { crate::store::log(&format!("network: {e:#}")); None } Err(_) => None }
}
/// Runs a network and returns all its answers as plain numbers.
fn run(net: &Net, shape: [usize; 4], d: &[f32]) -> Option<Vec<Vec<f32>>> {
    let f = || -> TractResult<Vec<Vec<f32>>> { let o = net.run(tvec!(Tensor::from_shape(&shape, d)?.into()))?; o.iter().map(|t| Ok(t.to_plain_array_view::<f32>()?.iter().copied().collect())).collect() };
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) { Ok(Ok(v)) => Some(v), Ok(Err(e)) => { crate::store::log(&format!("network: {e:#}")); None } Err(_) => None }
}

/// A part of a picture: 0 is left or top, 1 is right or bottom.
#[derive(Clone, Copy, Default, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Part { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
fn cut(p: &Pic, x: usize, y: usize, w: usize, h: usize) -> Pic { let mut c = Pic { w, h, px: Vec::with_capacity(w * h * 4) }; for r in y..y + h { c.px.extend_from_slice(&p.px[(r * p.w + x) * 4..(r * p.w + x + w) * 4]); } c }
/// The square around a part, `k` times as large as its longer side, moved into the picture.
fn square(p: &Pic, b: Part, k: f32) -> Pic {
    let s = ((b.w * p.w as f32).max(b.h * p.h as f32) * k).clamp(16.0, p.w.min(p.h) as f32) as usize; let f = |m: f32, n: usize| ((m * n as f32 - s as f32 / 2.0).max(0.0) as usize).min(n - s);
    cut(p, f(b.x + b.w / 2.0, p.w), f(b.y + b.h / 2.0, p.h), s, s)
}
/// A small JPEG of a part, for the tiles.
fn small(p: &Pic, b: Part, k: f32, side: usize) -> Vec<u8> { if p.w < 16 || p.h < 16 { return vec![]; } let c = square(p, b, k); let n = side.min(c.w); save::jpeg(&c.resized(n, n), 88).unwrap_or_default() }

// ---------- birds ----------
#[derive(serde::Deserialize)]
struct Head { names: Vec<(String, String, String, String)>, countries: Vec<(String, String, usize, usize)>, renamed: Vec<(usize, String, String, Vec<String>)>, soft: Vec<u16> }
/// The file `bird-names.ppv`: names of 10,964 birds, where and in which month they are seen, and the network.
pub struct Birds { h: Head, seen: Vec<u8>, net: Net }
#[derive(Clone, Debug, PartialEq)]
pub struct Name { pub id: u32, pub en: String, pub sci: String, pub vi: String, pub code: String }
/// What was found in one picture. The list has the best birds of the whole world, so that another country can be chosen later.
#[derive(Clone, Default, Debug, serde::Serialize, serde::Deserialize)]
pub struct Seen { /// was a bird recognized
    pub bird: bool, /// another animal; when both are false the names are only a guess
    #[serde(default)] pub animal: bool, pub at: Part, pub best: Vec<(u32, f32)>, /// the file with the animals was there
    #[serde(default)] pub full: bool }
pub const BIRD_FILE: &str = "bird-names.ppv";
pub const ANIMAL_FILE: &str = "animal-names.ppv";
fn places(name: &str) -> Vec<PathBuf> { let mut v = vec![]; if let Some(d) = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.to_path_buf())) { v.push(d.join(name)); v.push(d.join("data").join(name)); v.push(d.join("../Resources").join(name)); } v.push(crate::store::data_dir().join(name)); v }
/// The bird names, loaded at the first use. Nothing when the file is missing; a file that is added later is found.
fn birds() -> Option<Arc<Birds>> {
    static B: Mutex<Option<Arc<Birds>>> = Mutex::new(None);
    let mut b = B.lock().unwrap_or_else(|e| e.into_inner()); if b.is_none() { *b = places(BIRD_FILE).into_iter().find(|p| p.is_file()).and_then(|p| match Birds::read(&p) { Some(b) => Some(Arc::new(b)), None => { crate::store::log(&format!("{}: not a good bird file", p.display())); None } }); } b.clone()
}
/// Where the user puts the files with names: beside the program on Windows, else in the app's own folder, because the program itself cannot be written to there.
pub fn names_dir() -> PathBuf { if cfg!(windows) { if let Some(d) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())) { return d; } } crate::store::data_dir() }
pub fn have_birds() -> bool { places(BIRD_FILE).iter().any(|p| p.is_file()) }
pub fn have_animals() -> bool { places(ANIMAL_FILE).iter().any(|p| p.is_file()) }
/// Counts how much one bird is expected: natural logarithm of its share of all birds seen.
const NEVER: f32 = -19.6; const RARE: f32 = -15.0; const HELP: f32 = 0.4;
impl Birds {
    fn read(p: &Path) -> Option<Birds> {
        let d = decode::map(p).ok()?; let n = |i: usize| Some(u32::from_le_bytes(d.get(i..i + 4)?.try_into().ok()?) as usize); if d.get(..8)? != b"PPVBIRD1" { return None; }
        let a = n(8)?; let h: Head = serde_json::from_slice(d.get(12..12 + a)?).ok()?; let i = 12 + a; let s = n(i)?; let seen = d.get(i + 4..i + 4 + s)?.to_vec(); if h.countries.iter().any(|c| c.2 + c.3 * 14 > s) { return None; }
        Some(Birds { h, seen, net: load(d.get(i + 4 + s..)?, [2, 3, 224, 224])? })
    }
    pub fn name(&self, id: u32, country: &str) -> Name {
        let e = (String::new(), String::new(), String::new(), String::new()); let n = self.h.names.get(id as usize).unwrap_or(&e); let mut r = Name { id, en: n.0.clone(), sci: n.1.clone(), vi: n.2.clone(), code: n.3.clone() };
        if let Some(x) = self.h.renamed.iter().find(|x| x.0 == id as usize && x.3.iter().any(|c| c == country)) { r.en = x.1.clone(); r.sci = x.2.clone(); } r
    }
    /// Birds whose name in any language contains all the words.
    pub fn find(&self, q: &str, country: &str, month: usize) -> Vec<Name> {
        let q = plain(q); if q.len() < 2 { return vec![]; } let l = self.country(country);
        let mut v: Vec<(f32, Name)> = (0..self.h.names.len() as u32).map(|i| self.name(i, country)).filter(|n| { let s = plain(&format!("{} {} {}", n.en, n.sci, n.vi)); q.split_whitespace().all(|w| s.contains(w)) }).map(|n| (self.share(l, n.id, month), n)).collect();
        v.sort_by(|a, b| b.0.total_cmp(&a.0)); v.truncate(12); v.into_iter().map(|x| x.1).collect()
    }
    fn country(&self, c: &str) -> Option<&[u8]> { self.h.countries.iter().find(|x| x.0 == c).map(|x| &self.seen[x.2..x.2 + x.3 * 14]) }
    fn share(&self, c: Option<&[u8]>, id: u32, month: usize) -> f32 {
        let id = id as u16;
        let Some(c) = c else { return 0.0 }; let n = c.len() / 14; let at = |i: usize| u16::from_le_bytes([c[i * 2], c[i * 2 + 1]]); let (mut a, mut b) = (0, n); while a < b { let m = (a + b) / 2; if at(m) < id { a = m + 1; } else { b = m; } }
        if a < n && at(a) == id { let t = &c[n * 2 + a * 12..][..12]; let q = if (1..=12).contains(&month) { t[month - 1] } else { *t.iter().max().unwrap() }; if q > 0 { return q as f32 / 12.0 - 20.7; } }
        if self.h.soft.contains(&id) { RARE } else { NEVER }
    }
    /// The birds of a picture with their probability, for one country (or the whole world: "") and month (0: not known).
    fn rank(&self, s: &Seen, country: &str, month: usize) -> Vec<(u32, f32)> {
        let l = self.country(country); let mut v: Vec<(u32, f32)> = s.best.iter().map(|(i, z)| (*i, z + HELP * self.share(l, *i, month))).collect(); v.sort_by(|a, b| b.1.total_cmp(&a.1)); share_out(&mut v); v
    }
    /// Several shots of the same moment help each other: the middle of their results.
    fn agree(v: &[&Seen]) -> Seen {
        let mut m: HashMap<u32, (f32, usize)> = HashMap::new(); let low: f32 = v.iter().filter_map(|s| s.best.last()).map(|x| x.1).fold(-12.0, f32::min); for s in v { for (i, z) in &s.best { let e = m.entry(*i).or_default(); e.0 += z; e.1 += 1; } }
        let n = v.len().max(1) as f32; let mut best: Vec<(u32, f32)> = m.into_iter().map(|(i, (z, k))| (i, (z + (n - k as f32) * low) / n)).collect(); best.sort_by(|a, b| b.1.total_cmp(&a.1)); Seen { bird: v.iter().any(|s| s.bird), animal: v.iter().any(|s| s.animal), best, ..Default::default() }
    }
    fn classify(&self, c: &Pic) -> Option<Vec<(u32, f32)>> {
        const N: usize = 224; let c = c.resized_with(N, N, fast_image_resize::FilterType::Box); let mut d = vec![0f32; 2 * 3 * N * N];
        for y in 0..N { for x in 0..N { let q = &c.px[(y * N + x) * 4..]; for k in 0..3 { let v = (q[k] as f32 / 255.0 - [0.485, 0.456, 0.406][k]) / [0.229, 0.224, 0.225][k]; d[(k * N + y) * N + x] = v; d[((3 + k) * N + y) * N + N - 1 - x] = v; } } }
        let o = run(&self.net, [2, 3, N, N], &d)?; let o = o.first()?; let n = o.len() / 2; let m = n.min(self.h.names.len());
        let mut v: Vec<(u32, f32)> = (0..m).map(|i| (i as u32, (o[i] + o[n + i]) / 1.8)).collect(); let top = v.iter().map(|x| x.1).fold(f32::MIN, f32::max); let s = v.iter().map(|x| (x.1 - top).exp()).sum::<f32>().ln() + top; for x in &mut v { x.1 -= s; }
        v.sort_by(|a, b| b.1.total_cmp(&a.1)); v.truncate(120); Some(v)
    }
}

// ---------- other animals ----------
#[derive(serde::Deserialize)]
struct Zoo { names: Vec<(String, String, String)>, /// what is no animal: the first ones are birds
    birds: usize, others: usize, countries: Vec<(String, String, usize, usize)> }
/// The file `animal-names.ppv`: names of animals, 768 numbers for each that say how it looks, where it lives, and the network that turns a picture into such numbers.
pub struct Animals { h: Zoo, d: decode::Map, v: usize, seen: usize, net: Net }
/// The numbers of animals begin here, those of birds below.
pub const ZOO: u32 = 100_000; const DIM: usize = 768;
impl Animals {
    fn read(p: &Path) -> Option<Animals> {
        let d = decode::map(p).ok()?; let n = |i: usize| Some(u32::from_le_bytes(d.get(i..i + 4)?.try_into().ok()?) as usize); if d.get(..8)? != b"PPVZOO01" { return None; }
        let a = n(8)?; let h: Zoo = serde_json::from_slice(d.get(12..12 + a)?).ok()?; let seen = 16 + a; let s = n(12 + a)?; let v = seen + s; let e = v + (h.names.len() + h.birds + h.others) * DIM; if h.countries.iter().any(|c| c.2 + c.3 * 4 > s) { return None; }
        let net = load(d.get(e..)?, [1, 3, 224, 224])?; Some(Animals { h, v, seen, net, d })
    }
    fn name(&self, id: u32) -> Name { let e = (String::new(), String::new(), String::new()); let n = self.h.names.get((id - ZOO) as usize).unwrap_or(&e); Name { id, en: if n.0.is_empty() { n.1.clone() } else { n.0.clone() }, sci: n.1.clone(), vi: n.2.clone(), code: String::new() } }
    fn country(&self, c: &str) -> Option<HashMap<u32, f32>> { let x = self.h.countries.iter().find(|x| x.0 == c)?; let b = &self.d[self.seen + x.2..][..x.3 * 4]; Some(b.chunks_exact(4).map(|q| (u16::from_le_bytes([q[0], q[1]]) as u32, u16::from_le_bytes([q[2], q[3]]) as f32 / -2000.0)).collect()) }
    fn rank(&self, s: &Seen, country: &str) -> Vec<(u32, f32)> {
        let l = self.country(country); let mut v: Vec<(u32, f32)> = s.best.iter().map(|(i, z)| (*i, z + l.as_ref().map(|l| l.get(&(i - ZOO)).copied().unwrap_or(-20.0) * 0.5).unwrap_or(0.0))).collect(); v.sort_by(|a, b| b.1.total_cmp(&a.1)); share_out(&mut v); v
    }
    /// The nearest animals, and what the picture shows: 0 an animal, 1 a bird, 2 something else.
    fn classify(&self, c: &Pic) -> Option<(Vec<(u32, f32)>, u8)> {
        use rayon::prelude::*; const N: usize = 224; let c = c.resized_with(N, N, fast_image_resize::FilterType::Box); let mut d = vec![0f32; 3 * N * N];
        for (i, q) in c.px.chunks_exact(4).enumerate() { for k in 0..3 { d[k * N * N + i] = (q[k] as f32 / 255.0 - [0.48145466, 0.4578275, 0.40821073][k]) / [0.26862954, 0.261_302_6, 0.275_777_1][k]; } }
        let o = run(&self.net, [1, 3, N, N], &d)?; let x = unit(o.into_iter().next().filter(|x| x.len() == DIM)?); let m = self.h.names.len();
        let mut v: Vec<(u32, f32)> = self.d[self.v..self.v + (m + self.h.birds + self.h.others) * DIM].par_chunks_exact(DIM).enumerate().map(|(i, r)| { let (mut s, mut n) = (0.0, 0.0); for (a, b) in r.iter().zip(&x) { let a = *a as i8 as f32; s += a * b; n += a * a; } (i as u32, 100.0 * s / n.sqrt().max(1.0)) }).collect();
        let best = |v: &[(u32, f32)]| v.iter().map(|x| x.1).fold(f32::MIN, f32::max); let (a, b, z) = (best(&v[..m]), best(&v[m..m + self.h.birds]), best(&v[m + self.h.birds..])); let what = if a >= b && a >= z { 0 } else if b >= z { 1 } else { 2 };
        v.truncate(m); v.sort_by(|a, b| b.1.total_cmp(&a.1)); v.truncate(150); for x in &mut v { x.0 += ZOO; } Some((v, what))
    }
}
fn share_out(v: &mut [(u32, f32)]) { let Some(top) = v.first().map(|x| x.1) else { return }; let sum: f32 = v.iter().map(|x| (x.1 - top).exp()).sum(); for x in v { x.1 = (x.1 - top).exp() / sum; } }
fn animals() -> Option<Arc<Animals>> {
    static B: Mutex<Option<Arc<Animals>>> = Mutex::new(None);
    let mut b = B.lock().unwrap_or_else(|e| e.into_inner()); if b.is_none() { *b = places(ANIMAL_FILE).into_iter().find(|p| p.is_file()).and_then(|p| match Animals::read(&p) { Some(b) => Some(Arc::new(b)), None => { crate::store::log(&format!("{}: not a good animal file", p.display())); None } }); } b.clone()
}

/// Birds and other animals together. The animals are loaded only when they are needed, because they are large.
pub struct Names { b: Arc<Birds> }
pub fn names() -> Option<Names> { Some(Names { b: birds()? }) }
impl Names {
    /// Code and English name of all countries.
    pub fn countries(&self) -> impl Iterator<Item = (&str, &str)> { self.b.h.countries.iter().map(|c| (c.0.as_str(), c.1.as_str())) }
    pub fn name(&self, id: u32, country: &str) -> Name { if id >= ZOO { animals().map(|a| a.name(id)).unwrap_or(Name { id, en: String::new(), sci: String::new(), vi: String::new(), code: String::new() }) } else { self.b.name(id, country) } }
    pub fn rank(&self, s: &Seen, country: &str, month: usize) -> Vec<(u32, f32)> { if s.best.first().is_some_and(|x| x.0 >= ZOO) { animals().map(|a| a.rank(s, country)).unwrap_or_default() } else { self.b.rank(s, country, month) } }
    pub fn agree(&self, v: &[&Seen]) -> Seen { Birds::agree(v) }
    pub fn find(&self, q: &str, country: &str, month: usize) -> Vec<Name> {
        let mut v = self.b.find(q, country, month); let w = plain(q); if w.len() < 2 { return v; } let Some(a) = have_animals().then(animals).flatten() else { return v }; let l = a.country(country).unwrap_or_default();
        let mut z: Vec<(f32, u32)> = a.h.names.iter().enumerate().filter(|(_, n)| { let s = plain(&format!("{} {} {}", n.0, n.1, n.2)); w.split_whitespace().all(|x| s.contains(x)) }).map(|(i, _)| (l.get(&(i as u32)).copied().unwrap_or(-20.0), i as u32)).collect(); z.sort_by(|a, b| b.0.total_cmp(&a.0));
        v.truncate(7); v.extend(z.into_iter().take(5).map(|x| a.name(x.1 + ZOO))); v
    }
    /// Looks at the main bird or animal of a file. Also returns a small picture of it. `want`: 0 whatever it is, 1 a bird, 2 another animal.
    pub fn look(&self, p: &Path, want: u8) -> Result<(Seen, Vec<u8>), String> {
        // half the size is enough to find the bird, and much faster
        let af = focus::read(p).spots.first().copied(); let mut pic = decode::open(p, 4000, false)?.pic; let zoo = have_animals();
        let mut s = if want == 2 { None } else { af.and_then(|a| subject::quick_bird(&pic, a)) }; if s.is_none() { s = subject::main(&pic, af); }
        let part = |s: &subject::Subject| Part { x: s.x - s.w / 2.0, y: s.y - s.h / 2.0, w: s.w, h: s.h };
        // nothing found: the place where the camera focused, or the middle
        let middle = { let (x, y) = af.map(|s| (s.x, s.y)).unwrap_or((0.5, 0.5)); let w = if af.is_some() { 0.3 } else { 0.62 }; Part { x: (x - w / 2.0).clamp(0.0, 1.0 - w), y: (y - w / 2.0).clamp(0.0, 1.0 - w), w, h: w } };
        let mut kept: Option<(Vec<(u32, f32)>, u8, Part)> = None;
        // a person: no names of animals, and no long search. The user can still ask for a bird or an animal
        if let (Some(m), 0) = (s.filter(|s| s.kind == Kind::Person), want) { return Ok((Seen { at: part(&m), full: true, ..Default::default() }, small(&pic, part(&m), 1.1, 320))); }
        // birds that are hard to see
        let mut weak = false; if s.is_none() && want != 2 { s = subject::small_bird(&pic, af); weak = true; }
        if !s.is_some_and(|s| s.kind == Kind::Bird) || want == 2 {
            if zoo && want != 1 {
                let at = s.as_ref().filter(|s| s.kind != Kind::Person).map(part).unwrap_or(middle); let a = animals().ok_or("the animal names could not be loaded")?; let (l, what) = a.classify(&square(&pic, at, 1.12)).ok_or("the network failed")?;
                let (beast, man) = (s.is_some_and(|s| s.kind == Kind::Animal), s.is_some_and(|s| s.kind == Kind::Person)); if want == 2 || (what == 0 && !man) || (beast && what != 1) { return Ok((Seen { bird: false, animal: what == 0 || beast, at, best: l, full: true }, small(&pic, at, 1.25, 320))); }
                if what == 1 && !man { weak = true; s = Some(subject::Subject { kind: Kind::Bird, x: at.x + at.w / 2.0, y: at.y + at.h / 2.0, w: at.w, h: at.h, sure: 0.3 }); } else { kept = Some((l, what, at)); }
            }
            if want != 2 && !s.is_some_and(|s| s.kind == Kind::Bird) { s = s.and_then(|_| subject::small_bird(&pic, af)); }
        }
        let (bird, at) = match &s { Some(s) => (true, part(s)), None => (false, middle) }; let tiny = small(&pic, at, 1.3, 320);
        if !bird && want == 0 { if let Some((l, _, at)) = kept { return Ok((Seen { bird: false, animal: false, at, best: l, full: true }, small(&pic, at, 1.25, 320))); } }
        // a small bird is cut out of the full picture
        if (at.w * pic.w as f32).max(at.h * pic.h as f32) < 230.0 && pic.w.max(pic.h) > 3000 { if let Ok(f) = decode::open(p, 0, false) { if f.pic.w > pic.w { pic = f.pic; } } }
        let c = square(&pic, at, 1.12); let best = self.b.classify(&c).ok_or("the network failed")?;
        // it looks like a bird, but like none in particular: perhaps a monkey in a tree, a butterfly or only leaves
        let p = best.first().map(|x| x.1.exp()).unwrap_or(0.0); let mut bird = bird;
        if bird && want == 0 && zoo && (weak || p < 0.5) { match animals().and_then(|a| a.classify(&c)) { Some((l, 0)) => return Ok((Seen { bird: false, animal: true, at, best: l, full: true }, tiny)), Some((_, 2)) => bird = false, _ => if weak && p < 0.25 { bird = false; } } }
        Ok((Seen { bird, animal: false, at, best, full: zoo }, if tiny.is_empty() { small(&pic, at, 1.3, 320) } else { tiny }))
    }
}
/// Small letters without accents, so that "hong" finds "Hồng".
pub fn plain(s: &str) -> String {
    s.to_lowercase().chars().map(|c| match c { 'à'..='å' | 'ā' | 'ă' | 'ạ'..='ặ' => 'a', 'è'..='ë' | 'ẹ'..='ệ' => 'e', 'ì'..='ï' | 'ĩ' | 'ỉ'..='ị' => 'i', 'ò'..='ö' | 'ơ' | 'ọ'..='ợ' => 'o', 'ù'..='ü' | 'ũ' | 'ư' | 'ụ'..='ự' => 'u', 'ý' | 'ỳ'..='ỹ' => 'y', 'đ' => 'd', 'ñ' => 'n', 'ç' => 'c', '-' | '\'' | '’' => ' ', c => c }).collect()
}

// ---------- faces ----------
pub const V: usize = 128;
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Face { pub at: Part, pub sure: f32, /// 128 numbers that are similar for the same person
    pub v: Vec<i8> }
struct Found { sure: f32, b: [f32; 4], k: [[f32; 2]; 5] }
const SIDE: usize = 640;
fn detect(p: &Pic, out: &mut Vec<Found>, ox: f32, oy: f32, k: f32) {
    static M: OnceLock<Option<Net>> = OnceLock::new(); let Some(net) = M.get_or_init(|| load(include_bytes!("../assets/faces.onnx"), [1, 3, SIDE, SIDE])) else { return };
    let mut d = vec![0f32; 3 * SIDE * SIDE]; for y in 0..p.h.min(SIDE) { for x in 0..p.w.min(SIDE) { let q = &p.px[(y * p.w + x) * 4..]; for c in 0..3 { d[(c * SIDE + y) * SIDE + x] = q[2 - c] as f32; } } }
    let Some(o) = run(net, [1, 3, SIDE, SIDE], &d) else { return }; if o.len() != 12 { return; }
    for (l, s) in [8usize, 16, 32].into_iter().enumerate() {
        let n = SIDE / s; let (cls, obj, bb, kp) = (&o[l], &o[3 + l], &o[6 + l], &o[9 + l]);
        for i in 0..n * n {
            let sure = (cls[i].clamp(0.0, 1.0) * obj[i].clamp(0.0, 1.0)).sqrt(); if sure < 0.7 { continue; } let (x, y, s) = ((i % n) as f32, (i / n) as f32, s as f32);
            let (w, h) = (bb[i * 4 + 2].exp() * s, bb[i * 4 + 3].exp() * s); let (cx, cy) = ((x + bb[i * 4]) * s, (y + bb[i * 4 + 1]) * s); let mut e = [[0.0; 2]; 5]; for (j, q) in e.iter_mut().enumerate() { *q = [((kp[i * 10 + j * 2] + x) * s + ox) * k, ((kp[i * 10 + j * 2 + 1] + y) * s + oy) * k]; }
            out.push(Found { sure, b: [(cx - w / 2.0 + ox) * k, (cy - h / 2.0 + oy) * k, w * k, h * k], k: e });
        }
    }
}
/// The face turned upright and made 112 pixels large, as the network expects it.
fn upright(p: &Pic, k: &[[f32; 2]; 5], mirror: bool) -> Vec<f32> {
    const D: [[f32; 2]; 5] = [[38.2946, 51.6963], [73.5318, 51.5014], [56.0252, 71.7366], [41.5493, 92.3655], [70.7299, 92.2041]]; const N: usize = 112;
    // from the small picture back to the large one: turn, size and place
    let (mut ms, mut md) = ([0.0f32; 2], [0.0f32; 2]); for i in 0..5 { for c in 0..2 { ms[c] += D[i][c] / 5.0; md[c] += k[i][c] / 5.0; } }
    let (mut v, mut a, mut b) = (0.0, 0.0, 0.0); for i in 0..5 { let (x, y, u, w) = (D[i][0] - ms[0], D[i][1] - ms[1], k[i][0] - md[0], k[i][1] - md[1]); v += x * x + y * y; a += x * u + y * w; b += x * w - y * u; } let (a, b) = (a / v, b / v);
    let step = (a * a + b * b).sqrt(); let n = (step.ceil() as usize).clamp(1, 8); let mut d = vec![0f32; 3 * N * N];
    let at = |x: f32, y: f32| -> [f32; 3] { let (x, y) = (x.clamp(0.0, p.w as f32 - 1.001), y.clamp(0.0, p.h as f32 - 1.001)); let (i, j, f, g) = (x as usize, y as usize, x.fract(), y.fract()); let mut r = [0.0; 3]; for (dx, dy, w) in [(0, 0, (1.0 - f) * (1.0 - g)), (1, 0, f * (1.0 - g)), (0, 1, (1.0 - f) * g), (1, 1, f * g)] { let q = &p.px[((j + dy).min(p.h - 1) * p.w + (i + dx).min(p.w - 1)) * 4..]; for c in 0..3 { r[c] += q[c] as f32 * w; } } r };
    for y in 0..N { for x in 0..N { let mut s = [0.0; 3]; for j in 0..n { for i in 0..n { let (u, w) = (x as f32 + (i as f32 + 0.5) / n as f32 - 0.5 - ms[0], y as f32 + (j as f32 + 0.5) / n as f32 - 0.5 - ms[1]); let c = at(a * u - b * w + md[0], b * u + a * w + md[1]); for q in 0..3 { s[q] += c[q]; } } } let x = if mirror { N - 1 - x } else { x }; for c in 0..3 { d[(c * N + y) * N + x] = s[c] / (n * n) as f32; } } }
    d
}
/// All faces of a file that are large enough, each with a small picture.
pub fn faces(p: &Path) -> Result<Vec<(Face, Vec<u8>)>, String> {
    static M: OnceLock<Option<Net>> = OnceLock::new(); let net = M.get_or_init(|| load(include_bytes!("../assets/people.onnx"), [2, 3, 112, 112])).as_ref().ok_or("the network failed")?;
    let pic = decode::open(p, 2200, false)?.pic; let long = pic.w.max(pic.h); if pic.w < 40 || pic.h < 40 { return Ok(vec![]); }
    let mut l = vec![]; let at = |side: usize| { let r = (side as f32 / long as f32).min(1.0); let (w, h) = (((pic.w as f32 * r) as usize).max(1), ((pic.h as f32 * r) as usize).max(1)); (pic.resized_with(w, h, fast_image_resize::FilterType::Bilinear), 1.0 / r) };
    let (a, k) = at(SIDE); detect(&a, &mut l, 0.0, 0.0, k);
    // a second time in four parts, for small faces
    if long > SIDE * 5 / 4 { let (a, k) = at(1240); let put = |n: usize| if n > SIDE { vec![0, n - SIDE] } else { vec![0] }; for y in put(a.h) { for x in put(a.w) { let c = cut(&a, x, y, SIDE.min(a.w - x), SIDE.min(a.h - y)); detect(&c, &mut l, x as f32, y as f32, k); } } }
    l.sort_by(|a, b| b.sure.total_cmp(&a.sure)); let mut keep: Vec<Found> = vec![];
    for f in l { let same = |o: &Found| { let c = |a: usize| ((f.b[a] + f.b[a + 2]).min(o.b[a] + o.b[a + 2]) - f.b[a].max(o.b[a])).max(0.0); let i = c(0) * c(1); i > 0.35 * (f.b[2] * f.b[3]).min(o.b[2] * o.b[3]) }; if f.b[2] >= long as f32 * 0.014 && f.b[2] >= 22.0 && !keep.iter().any(same) { keep.push(f); } }
    keep.truncate(40); let mut out = vec![];
    for f in keep {
        let mut d = upright(&pic, &f.k, false); d.extend(upright(&pic, &f.k, true)); let Some(o) = run(net, [2, 3, 112, 112], &d) else { continue }; let Some(o) = o.first().filter(|o| o.len() == 2 * V) else { continue };
        let mut v: Vec<f32> = (0..V).map(|i| o[i] + o[V + i]).collect(); let n = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6); for x in &mut v { *x /= n; }
        let at = Part { x: (f.b[0] / pic.w as f32).max(0.0), y: (f.b[1] / pic.h as f32).max(0.0), w: f.b[2] / pic.w as f32, h: f.b[3] / pic.h as f32 };
        out.push((Face { at, sure: f.sure, v: v.iter().map(|x| (x * 250.0).round().clamp(-127.0, 127.0) as i8).collect() }, small(&pic, at, 1.5, 200)));
    }
    Ok(out)
}
pub fn wide(v: &[i8]) -> Vec<f32> { unit(v.iter().map(|x| *x as f32).collect()) }
fn unit(mut v: Vec<f32>) -> Vec<f32> { let n = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6); for x in &mut v { *x /= n; } v }
pub fn like(a: &[f32], b: &[f32]) -> f32 { a.iter().zip(b).map(|(x, y)| x * y).sum() }
fn middle(v: &[Vec<f32>], g: &[usize]) -> Vec<f32> { let mut s = vec![0.0; V]; for i in g { for (a, b) in s.iter_mut().zip(&v[*i]) { *a += b; } } unit(s) }
/// Puts faces of the same person together. Rather two groups for one person than two persons in one group.
pub fn together(v: &[Vec<f32>]) -> Vec<Vec<usize>> {
    use rayon::prelude::*; const JOIN: f32 = 0.5; const MERGE: f32 = 0.6;
    let mut g: Vec<Vec<usize>> = vec![]; let mut c: Vec<Vec<f32>> = vec![];
    let best = |c: &[Vec<f32>], x: &[f32], no: usize| -> Option<(usize, f32)> { let f = |(i, y): (usize, &Vec<f32>)| (i, if i == no { -1.0 } else { like(x, y) }); let m = |a: (usize, f32), b: (usize, f32)| if b.1 > a.1 { b } else { a }; if c.len() > 400 { c.par_iter().enumerate().map(f).reduce_with(m) } else { c.iter().enumerate().map(f).reduce(m) } };
    for i in 0..v.len() { match best(&c, &v[i], usize::MAX) { Some((k, s)) if s > JOIN => { g[k].push(i); c[k] = middle(v, &g[k]); } _ => { g.push(vec![i]); c.push(v[i].clone()); } } }
    for _ in 0..12 {
        // two groups that are each other's nearest are joined
        let near: Vec<Option<(usize, f32)>> = (0..c.len()).into_par_iter().map(|i| best(&c, &c[i], i)).collect(); let mut any = false;
        for i in 0..c.len() { if let Some((k, s)) = near[i] { if s > MERGE && k > i && near[k].is_some_and(|x| x.0 == i) { let t = std::mem::take(&mut g[k]); g[i].extend(t); any = true; } } }
        if !any { break; } g.retain(|x| !x.is_empty()); c = g.iter().map(|x| middle(v, x)).collect();
    }
    // every face goes to the group it fits best
    for _ in 0..2 { if c.is_empty() { break; } let to: Vec<usize> = v.par_iter().map(|x| best(&c, x, usize::MAX).unwrap().0).collect(); g = vec![vec![]; c.len()]; for (i, k) in to.into_iter().enumerate() { g[k].push(i); } g.retain(|x| !x.is_empty()); c = g.iter().map(|x| middle(v, x)).collect(); }
    g.sort_by_key(|x| std::cmp::Reverse(x.len())); g
}
/// How well a face fits a person that is already known by some faces.
pub fn fits(x: &[f32], known: &[Vec<f32>]) -> f32 { if known.is_empty() { return -1.0; } let all: Vec<usize> = (0..known.len()).collect(); let top = known.iter().map(|k| like(x, k)).fold(-1.0, f32::max); like(x, &middle(known, &all)).max(top - 0.06) }
pub const KNOWN: f32 = 0.5;

// ---------- pictures that look alike ----------
/// How a picture looks from far away: 12 × 8 fields of brightness and colour.
pub fn glance(p: &Pic) -> Vec<f32> { let c = p.resized_with(12, 8, fast_image_resize::FilterType::Box); let mut v: Vec<f32> = vec![]; for q in c.px.chunks_exact(4) { let (r, g, b) = (q[0] as f32, q[1] as f32, q[2] as f32); v.extend([(r + g + b) / 3.0, (r - g) * 0.8, (b - g) * 0.8]); } for k in 0..3 { let m = v.iter().skip(k).step_by(3).sum::<f32>() / 96.0; if k == 0 { for x in v.iter_mut().skip(k).step_by(3) { *x -= m; } } } unit(v) }
pub struct Shot { pub time: i64, /// file name without its ending: a RAW and a JPEG of the same shot
    pub stem: String, pub look: Option<Vec<f32>> }
/// Splits a list (in the order of time) into groups of shots that belong together. `how`: 0 only a burst, 1 the same scene, 2 loose.
pub fn bursts(v: &[Shot], how: usize) -> Vec<Vec<usize>> {
    let (close, gap, thr, far) = [(1, 4, 0.86, 0.985), (2, 30, 0.62, 0.95), (10, 600, 0.35, 0.86)][how.min(2)]; let mut g: Vec<Vec<usize>> = vec![];
    for i in 0..v.len() {
        let near = |a: &Shot, b: &Shot| -> bool {
            if a.stem == b.stem { return true; } let s = match (&a.look, &b.look) { (Some(x), Some(y)) => like(x, y), _ => 0.0 }; let d = if a.time == 0 || b.time == 0 { i64::MAX } else { (a.time - b.time).abs() };
            (d <= close && s > 0.1) || (d <= gap && s >= thr) || s >= far
        };
        match g.last_mut() { Some(l) if l.iter().rev().take(3).any(|k| near(&v[*k], &v[i])) => l.push(i), _ => g.push(vec![i]) }
    }
    g
}
/// Counts of things in lists.
pub fn count<K: std::hash::Hash + Eq>(i: impl Iterator<Item = K>) -> HashMap<K, usize> { let mut m = HashMap::new(); for k in i { *m.entry(k).or_default() += 1; } m }

#[cfg(test)]
mod tests {
    use super::*;
    fn v(k: usize, n: f32) -> Vec<f32> { let mut x = vec![0.02; V]; x[k] = 1.0; x[k + 40] = n; unit(x) }
    #[test] fn networks_load() { assert!(load(include_bytes!("../assets/faces.onnx"), [1, 3, SIDE, SIDE]).is_some()); assert!(load(include_bytes!("../assets/people.onnx"), [2, 3, 112, 112]).is_some()); }
    #[test] fn faces_are_grouped() { let l = vec![v(1, 0.1), v(2, 0.1), v(1, 0.3), v(2, 0.4), v(1, 0.0), v(3, 0.0)]; let g = together(&l); assert_eq!(g[0], [0, 2, 4]); assert_eq!(g[1], [1, 3]); assert_eq!(g.len(), 3); assert!(fits(&l[0], &[l[2].clone(), l[4].clone()]) > KNOWN && fits(&l[0], &[l[1].clone()]) < KNOWN); }
    #[test] fn bursts_are_found() { let s = |time, stem: &str, k| Shot { time, stem: stem.into(), look: Some(v(k, 0.0)) }; let l = [s(10, "a", 1), s(11, "b", 1), s(11, "c", 1), s(500, "d", 2), s(500, "d", 2), s(9000, "e", 3)]; assert_eq!(bursts(&l, 1), [vec![0, 1, 2], vec![3, 4], vec![5]]); }
    #[test] fn accents_do_not_matter() { assert_eq!(plain("Hút mật họng tím ĐẦU"), "hut mat hong tim dau"); }
}
