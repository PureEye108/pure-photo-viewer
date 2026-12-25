//! Where the camera focused (written in the file by the camera) and how sharp the picture really is there (measured in its pixels).
use crate::{decode::{self, Pic}, subject::{self, Subject}};
use std::path::Path;

/// One focus area. Everything is a part of the picture: 0 is left or top, 1 is right or bottom, upright.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Af { pub spots: Vec<Spot>, /// What the camera itself said: in focus or not.
    pub camera: Option<bool> }

struct Dir<'a> { d: &'a [u8], base: usize, at: usize, le: bool }
fn n16(d: &[u8], i: usize, le: bool) -> Option<u16> { let b: [u8; 2] = d.get(i..i.checked_add(2)?)?.try_into().ok()?; Some(if le { u16::from_le_bytes(b) } else { u16::from_be_bytes(b) }) }
fn n32(d: &[u8], i: usize, le: bool) -> Option<usize> { let b: [u8; 4] = d.get(i..i.checked_add(4)?)?.try_into().ok()?; Some(if le { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) } as usize) }
impl<'a> Dir<'a> {
    fn tiff(d: &'a [u8], base: usize) -> Option<Dir<'a>> { let le = match d.get(base..base + 2)? { b"II" => true, b"MM" => false, _ => return None }; Some(Dir { d, base, at: base + n32(d, base + 4, le)?, le }) }
    /// The bytes of a tag and where they start.
    fn get(&self, id: u16) -> Option<(usize, &'a [u8])> {
        let n = n16(self.d, self.at, self.le)? as usize;
        let e = (0..n).map(|i| self.at + 2 + i * 12).find(|e| n16(self.d, *e, self.le) == Some(id))?;
        let size = match n16(self.d, e + 2, self.le)? { 1 | 2 | 6 | 7 => 1, 3 | 8 => 2, 4 | 9 | 11 | 13 => 4, _ => 8 } * n32(self.d, e + 4, self.le)?;
        let a = if size <= 4 { e + 8 } else { self.base + n32(self.d, e + 8, self.le)? };
        Some((a, self.d.get(a..a.checked_add(size)?)?))
    }
    fn sub(&self, id: u16) -> Option<Dir<'a>> { let (a, _) = self.get(id)?; Some(Dir { d: self.d, base: self.base, at: self.base + n32(self.d, a, self.le)?, le: self.le }) }
    fn shorts(&self, id: u16) -> Option<Vec<u16>> { self.get(id).map(|(_, b)| b.chunks_exact(2).map(|c| if self.le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) }).collect()) }
    fn number(&self, id: u16) -> Option<f32> { let (a, b) = self.get(id)?; if b.len() >= 4 { n32(self.d, a, self.le).map(|v| v as f32) } else { n16(self.d, a, self.le).map(|v| v as f32) } }
}

/// Reads the focus point from the camera's notes. Known: Nikon with live view AF or mirrorless, Canon, Sony, Fujifilm, Panasonic, and phones that write a subject area.
pub fn read(p: &Path) -> Af {
    let Ok(d) = decode::map(p) else { return Af::default() };
    let o; let mut a;
    if d.starts_with(&[0xff, 0xd8]) { let Some(e) = crate::meta::exif_of(&d) else { return Af::default() }; o = crate::meta::orientation(&e); a = Dir::tiff(&e, 0).and_then(|t| from_exif(&t)); }
    else if d.starts_with(b"FUJIFILMCCD-RAW") {
        // the camera's JPEG inside the RAF file has all notes
        let i = n32(&d, 84, false).unwrap_or(0); let Some(e) = d.get(i..).and_then(crate::meta::exif_of) else { return Af::default() }; o = crate::meta::orientation(&e); a = Dir::tiff(&e, 0).and_then(|t| from_exif(&t));
    } else if d.get(4..12) == Some(b"ftypcrx ") {
        let head = &d[..d.len().min(200_000)]; let f = |s: &[u8]| head.windows(4).position(|w| w == s).map(|i| i + 4);
        o = f(b"CMT1").map(|i| crate::meta::orientation(&head[i..])).unwrap_or(1); a = f(b"CMT3").and_then(|i| Dir::tiff(head, i)).and_then(|m| canon(&m, true));
    } else {
        o = crate::meta::orientation(&d); a = Dir::tiff(&d, 0).and_then(|t| from_exif(&t));
        // Panasonic keeps its notes in the JPEG inside the RAW file
        if a.is_none() { if let Some((_, j)) = Dir::tiff(&d, 0).and_then(|t| t.get(0x2e)) { if let Some(e) = crate::meta::exif_of(j) { a = Dir::tiff(&e, 0).and_then(|t| from_exif(&t)); } } }
    }
    let mut a = a.unwrap_or_default();
    a.spots.retain(|s| s.x.is_finite() && s.y.is_finite() && (0.0..=1.0).contains(&s.x) && (0.0..=1.0).contains(&s.y) && (0.0..=1.0).contains(&s.w) && (0.0..=1.0).contains(&s.h));
    for s in &mut a.spots { *s = turn(*s, o); }
    a
}
fn turn(s: Spot, o: u8) -> Spot {
    let (x, y) = match o { 2 => (1.0 - s.x, s.y), 3 => (1.0 - s.x, 1.0 - s.y), 4 => (s.x, 1.0 - s.y), 5 => (s.y, s.x), 6 => (1.0 - s.y, s.x), 7 => (1.0 - s.y, 1.0 - s.x), 8 => (s.y, 1.0 - s.x), _ => (s.x, s.y) };
    let (w, h) = if o >= 5 { (s.h, s.w) } else { (s.w, s.h) }; Spot { x, y, w, h }
}
fn from_exif(t: &Dir) -> Option<Af> {
    let x = t.sub(0x8769)?; let make = t.get(0x10f).map(|(_, b)| String::from_utf8_lossy(b).to_lowercase()).unwrap_or_default();
    let size = (x.number(0xa002).unwrap_or(0.0), x.number(0xa003).unwrap_or(0.0));
    let notes = x.get(0x927c).and_then(|(a, b)| {
        let dir = |base, at, le| Dir { d: t.d, base, at, le };
        if b.starts_with(b"Nikon\0") { let m = Dir::tiff(t.d, a + 10)?; nikon(&m) }
        else if b.starts_with(b"FUJIFILM") { let m = dir(a, a + n32(b, 8, true)?, true); let v = m.shorts(0x1023)?; one(v.first()?, v.get(1)?, size.0, size.1, 0.0) }
        else if b.starts_with(b"Panasonic") { let (_, v) = dir(t.base, a + 12, t.le).get(0x4d)?; let r = |i: usize| Some(n32(v, i, t.le)? as f32 / n32(v, i + 4, t.le)? as f32); Some(Af { spots: vec![Spot { x: r(0)?, y: r(8)?, w: 0.0, h: 0.0 }], camera: None }) }
        else if make.starts_with("sony") { let v = dir(t.base, a + if b.starts_with(b"SONY") { 12 } else { 0 }, t.le).shorts(0x2027)?; one(v.get(2)?, v.get(3)?, *v.first()? as f32, *v.get(1)? as f32, 0.0) }
        else if make.starts_with("canon") { canon(&dir(t.base, a, t.le), t.get(0x110).is_some_and(|(_, m)| String::from_utf8_lossy(m).contains("EOS"))) }
        else { None }
    });
    notes.or_else(|| {
        // phones and some cameras: the middle of the main subject
        let v = x.shorts(0x9214)?; let (w, h) = match v.len() { 3 => (v[2], v[2]), 4 => (v[2], v[3]), 2 => (0, 0), _ => return None };
        if size.0 < 1.0 || size.1 < 1.0 || (v[0], v[1]) == (0, 0) { return None; }
        Some(Af { spots: vec![Spot { x: v[0] as f32 / size.0, y: v[1] as f32 / size.1, w: w as f32 / size.0, h: h as f32 / size.1 }], camera: None })
    })
}
fn one(x: &u16, y: &u16, w: f32, h: f32, s: f32) -> Option<Af> { if w < 1.0 || h < 1.0 || (*x, *y) == (0, 0) { return None; } Some(Af { spots: vec![Spot { x: *x as f32 / w, y: *y as f32 / h, w: s, h: s }], camera: None }) }
fn nikon(m: &Dir) -> Option<Af> {
    let (_, b) = m.get(0xb7)?; let v = |i: usize| n16(b, i, m.le).map(|v| v as f32);
    // where the numbers are depends on the generation of the camera
    let (at, there, ok) = match b.get(..4)? { b"0100" => (0x10, *b.get(4)? == 1, b.get(0x1c)), b"0101" => (0x46, *b.get(4)? == 1, b.get(0x52)), b"0300" | b"0301" => (0x2a, *b.get(7)? == 1, None), b"0400" | b"0401" | b"0402" => (0x3e, *b.get(7)? == 1, b.get(0x4a)), _ => return None };
    let (w, h) = (v(at)?, v(at + 2)?); if !there || w < 1.0 || h < 1.0 { return None; }
    let (x, y, aw, ah) = (v(at + 4)?, v(at + 6)?, v(at + 8)?, v(at + 10)?); if x == 0.0 && y == 0.0 { return None; }
    Some(Af { spots: vec![Spot { x: x / w, y: y / h, w: aw / w, h: ah / h }], camera: ok.map(|o| *o == 1) })
}
fn canon(m: &Dir, eos: bool) -> Option<Af> {
    let v = m.shorts(0x26)?; let n = *v.get(2)? as usize; let (w, h) = (*v.get(6)? as f32, *v.get(7)? as f32);
    if n == 0 || n > 2000 || w < 1.0 || h < 1.0 || v.len() < 8 + n * 4 + n.div_ceil(16) { return None; }
    let g = |k: usize, i: usize| v[8 + k * n + i] as i16 as f32;
    // the numbers count from the middle of the picture; EOS cameras count upwards, compact cameras downwards
    let spots: Vec<Spot> = (0..n).filter(|i| v[8 + 4 * n + i / 16] >> (i % 16) & 1 == 1).map(|i| Spot { x: 0.5 + g(2, i) / w, y: 0.5 + g(3, i) / h * if eos { -1.0 } else { 1.0 }, w: g(0, i).abs() / w, h: g(1, i).abs() / h }).filter(|s| s.w > 0.0).collect();
    (!spots.is_empty()).then_some(Af { spots, camera: Some(true) })
}

/// How wide the edges are in one small square of the picture, in pixels. Sharp edges are about 0.5 to 1 wide.
#[derive(Clone, Copy, Debug)]
pub struct Cell { pub x: f32, pub y: f32, pub blur: f32 }
#[derive(Clone, Default, Debug)]
pub struct Report { pub af: Af, pub cells: Vec<Cell>, /// size of one square as a part of the picture
    pub cw: f32, pub ch: f32, /// edge width where the camera focused
    pub at_spot: Option<f32>, /// the sharpest place of the whole picture
    pub best: Option<Cell>, /// the person, bird or animal, and its edge width
    pub subject: Option<Subject>, pub on_subject: Option<f32> }
/// What the filter needs to know about a file.
#[derive(Clone, Copy, Default, Debug, serde::Serialize, serde::Deserialize)]
pub struct Short { pub kind: Option<subject::Kind>, pub blur: Option<f32> }
impl Report { pub fn short(&self) -> Short { Short { kind: self.subject.map(|s| s.kind), blur: self.on_subject } } }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict { Sharp, Soft, Blurred, Unknown }
pub const SHARP: f32 = 1.1; pub const SOFT: f32 = 1.9;
pub fn verdict(b: Option<f32>) -> Verdict { match b { None => Verdict::Unknown, Some(b) if b <= SHARP => Verdict::Sharp, Some(b) if b <= SOFT => Verdict::Soft, _ => Verdict::Blurred } }

const SIDE: usize = 64; const REACH: usize = 12;
/// Edge width from the steepest step between neighbours, compared with the whole height of the edge: a blurred edge climbs slowly.
fn width_of(step: f32, all: f32) -> f32 {
    let r = (step / all).clamp(0.02, 0.98); let l = (1.0 - r * r).ln(); let a = 0.147; let k = 2.0 / (std::f32::consts::PI * a) + l / 2.0;
    let inv = ((k * k - l / a).sqrt() - k).sqrt(); 0.5 / (std::f32::consts::SQRT_2 * inv)
}
fn cell(g: &[u8], w: usize, h: usize, x0: usize, y0: usize) -> Option<f32> {
    let mut found = vec![];
    for turned in [false, true] {
        let (st, along) = if turned { (w, h) } else { (1, w) }; let at = |x: usize, y: usize| if turned { (x, y) } else { (y, x) };
        // the steepest place in every line, with the height of the edge it belongs to
        let mut l: Vec<(f32, f32)> = vec![]; let mut noise = vec![];
        for line in (0..SIDE).step_by(2) {
            let (row, _) = at(if turned { x0 + line } else { 0 }, y0 + line); let base = if turned { x0 + line } else { row * w }; let from = if turned { y0 } else { x0 };
            let v = |i: usize| g[base + i * st] as f32; let (mut b, mut bi) = (0.0f32, 0);
            for i in from..(from + SIDE).min(along - 1) { let d = (v(i + 1) - v(i)).abs(); if i % 7 == 0 { noise.push(d); } if d > b { b = d; bi = i; } }
            let (a, z) = (bi.saturating_sub(REACH / 2), (bi + 1 + REACH / 2).min(along - 1)); let up = v(bi + 1) >= v(bi);
            // follow the edge both ways while it keeps going in the same direction
            let (mut lo, mut hi) = (v(bi), v(bi + 1)); for i in (a..bi).rev() { let q = v(i); if (up && q <= lo + 1.0) || (!up && q >= lo - 1.0) { lo = q; } else { break; } } for i in bi + 2..=z { let q = v(i); if (up && q >= hi - 1.0) || (!up && q <= hi + 1.0) { hi = q; } else { break; } }
            l.push((b, (hi - lo).abs().max(b)));
        }
        noise.sort_by(f32::total_cmp); let n = noise.get(noise.len() / 2).copied().unwrap_or(0.0);
        l.retain(|e| e.1 >= 22.0 && e.1 > n * 7.0); if l.len() < 5 { continue; }
        l.sort_by(|a, b| b.1.total_cmp(&a.1)); l.truncate((l.len() / 2).max(5));
        let mut q: Vec<f32> = l.iter().map(|e| width_of(e.0, e.1)).collect(); q.sort_by(f32::total_cmp); found.push(q[q.len() / 3]);
    }
    match found[..] { [a, b] => Some((a * b).sqrt()), [a] => Some(a), _ => None }
}
/// The usual difference between neighbours in the flattest part of a square: the grain.
fn grain(g: &[u8], w: usize, x0: usize, y0: usize) -> f32 { let mut q: Vec<u32> = (0..16).map(|k| { let (x, y) = (x0 + k % 4 * 16, y0 + k / 4 * 16); (0..12).map(|j| (0..12).map(|i| { let p = (y + j) * w + x + i; (2 * g[p + 1] as i32 - g[p] as i32 - g[p + 2] as i32).unsigned_abs() }).sum::<u32>()).sum() }).collect(); q.sort(); q[2] as f32 / 144.0 / 2.0 }
/// Measures the whole picture. It must have all pixels: a smaller copy always looks sharp.
pub fn measure(p: &Pic, af: Af) -> Report {
    use rayon::prelude::*;
    let (w, h) = (p.w, p.h); if w < SIDE * 4 || h < SIDE * 4 { return Report { af, ..Default::default() }; }
    let g: Vec<u8> = p.px.par_chunks_exact(4).map(decode::luma).collect(); let (nx, ny) = (w / SIDE, h / SIDE);
    // grain looks like sharp detail: noisy squares are measured in a slightly smoothed copy, and the smoothing is taken off the result
    let mut soft = g.clone(); soft.par_chunks_exact_mut(w).enumerate().filter(|(y, _)| *y > 0 && *y + 1 < h).for_each(|(y, row)| for x in 1..w - 1 { let i = y * w + x; let t = |k: usize| g[k - 1] as u32 + g[k] as u32 + g[k + 1] as u32; row[x] = ((t(i - w) + t(i) + t(i + w)) / 9) as u8; });
    let cells: Vec<Cell> = (0..nx * ny).into_par_iter().filter_map(|i| { let (x, y) = (i % nx * SIDE, i / nx * SIDE); let b = if grain(&g, w, x, y) > 2.5 { cell(&soft, w, h, x, y).map(|b| (b * b - 0.67).max(0.06).sqrt()) } else { cell(&g, w, h, x, y) }; b.map(|b| Cell { x: x as f32 / w as f32, y: y as f32 / h as f32, blur: b }) }).collect();
    let (cw, ch) = (SIDE as f32 / w as f32, SIDE as f32 / h as f32);
    // the focus area, at least a few squares large, because the camera's box is often a little beside the edge
    let mut near: Vec<f32> = cells.iter().filter(|c| af.spots.iter().any(|s| { let (mx, my) = ((s.w / 2.0).max(cw * 2.0), (s.h / 2.0).max(ch * 2.0)); (c.x + cw / 2.0 - s.x).abs() <= mx && (c.y + ch / 2.0 - s.y).abs() <= my })).map(|c| c.blur).collect();
    near.sort_by(f32::total_cmp); let at_spot = (!near.is_empty()).then(|| near[near.len() / 5]);
    let mut all = cells.clone(); all.sort_by(|a, b| a.blur.total_cmp(&b.blur)); let best = all.get(all.len() / 200).copied();
    Report { af, cells, cw, ch, at_spot, best, ..Default::default() }
}
/// Reads and measures one file. RAW files are measured in the camera's own full picture, or developed if that is too small.
pub fn check(p: &Path) -> Result<Report, String> {
    let af = read(p); let mut s = decode::open(p, 0, false)?;
    if decode::is_raw(p) && !s.developed { let i = crate::meta::read(p); if s.pic.w.max(s.pic.h) * 10 < i.w.max(i.h) * 6 { s = decode::open(p, 0, true)?; } }
    let at = af.spots.first().copied(); let mut r = measure(&s.pic, af);
    r.subject = subject::main(&s.pic, at);
    if let Some(b) = r.subject {
        // only the middle of its frame: the corners show the background
        let mut v: Vec<f32> = r.cells.iter().filter(|c| { let (dx, dy) = ((c.x + r.cw / 2.0 - b.x) / (b.w / 2.0).max(r.cw), (c.y + r.ch / 2.0 - b.y) / (b.h / 2.0).max(r.ch)); dx * dx + dy * dy <= 0.85 }).map(|c| c.blur).collect();
        v.sort_by(f32::total_cmp); r.on_subject = (v.len() > 1).then(|| v[v.len() / 5]);
    }
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn edges(s: f32) -> Pic { let mut p = Pic::new(512, 512, [0, 0, 0, 255]); for y in 0..512 { for x in 0..512 { let f = |v: usize| { let d = 16.0 - ((v % 64) as f32 - 31.5).abs(); if s < 0.01 { (d > 0.0) as u8 as f32 } else { 1.0 / (1.0 + (-d * 1.7 / s).exp()) } }; let v = (40.0 + 160.0 * (f(x) * 0.5 + f(y) * 0.5)).round() as u8; p.px[(y * 512 + x) * 4..][..3].fill(v); } } p }
    #[test]
    fn blur_is_measured() {
        let af = || Af { spots: vec![Spot { x: 0.5, y: 0.5, w: 0.2, h: 0.2 }], camera: None };
        let v: Vec<f32> = [0.0, 1.0, 2.0, 4.0].iter().map(|s| measure(&edges(*s), af()).at_spot.unwrap()).collect();
        assert!(v[0] < 0.7 && v[1] < SHARP && v[2] > SHARP && v[2] < 2.6 && v[3] > SOFT, "{v:?}");
        assert_eq!(measure(&Pic::new(512, 512, [90, 90, 90, 255]), af()).at_spot, None);
    }
    #[test]
    fn spots_turn_with_the_picture() { let s = Spot { x: 0.1, y: 0.2, w: 0.3, h: 0.4 }; let near = |a: Spot, b: Spot| (a.x - b.x).abs() + (a.y - b.y).abs() + (a.w - b.w).abs() + (a.h - b.h).abs() < 1e-5; assert!(near(turn(s, 6), Spot { x: 0.8, y: 0.1, w: 0.4, h: 0.3 })); assert!(near(turn(turn(s, 6), 8), s)); assert!(near(turn(turn(s, 3), 3), s)); }
}
