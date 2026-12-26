//! Finds people, birds and other animals in a picture, on this computer only (network YOLOX-s by Megvii, Apache-2.0).
use crate::{decode::Pic, focus::Spot};
use std::sync::OnceLock;
use tract_onnx::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Kind { Person, Bird, Animal }
/// Something living in the picture. Middle and size are parts of the picture, like `Spot`.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Subject { pub kind: Kind, pub sure: f32, pub x: f32, pub y: f32, pub w: f32, pub h: f32 }

const N: usize = 640;
/// The numbers of the network are stored with 16 bits to save space.
fn net() -> Option<&'static crate::know::Net> { static M: OnceLock<Option<crate::know::Net>> = OnceLock::new(); M.get_or_init(|| crate::know::load(include_bytes!("../assets/subjects.onnx"), [1, 3, N, N])).as_ref() }
pub fn half(b: u16) -> f32 {
    let (s, e, m) = ((b >> 15) as u32, (b >> 10 & 31) as u32, (b & 1023) as u32);
    match e { 0 => (m as f32) * 2f32.powi(-24) * if s == 1 { -1.0 } else { 1.0 }, 31 => f32::from_bits(s << 31 | 0x7f80_0000 | m << 13), _ => f32::from_bits(s << 31 | (e + 112) << 23 | m << 13) }
}
/// Looks at a part of the picture (in pixels).
fn look(p: &Pic, x0: usize, y0: usize, w: usize, h: usize) -> Vec<Subject> { net().map(|n| look_with::<N>(n, p, x0, y0, w, h)).unwrap_or_default() }
fn look_with<const N: usize>(net: &crate::know::Net, p: &Pic, x0: usize, y0: usize, w: usize, h: usize) -> Vec<Subject> {
    let mut c = Pic { w, h, px: Vec::with_capacity(w * h * 4) }; for y in y0..y0 + h { c.px.extend_from_slice(&p.px[(y * p.w + x0) * 4..(y * p.w + x0 + w) * 4]); }
    let r = (N as f32 / w as f32).min(N as f32 / h as f32); let (sw, sh) = (((w as f32 * r) as usize).clamp(1, N), ((h as f32 * r) as usize).clamp(1, N)); let c = c.resized_with(sw, sh, fast_image_resize::FilterType::Bilinear);
    // blue, green, red; the rest is grey
    let mut d = vec![114f32; 3 * N * N]; for y in 0..sh { for x in 0..sw { let q = &c.px[(y * sw + x) * 4..]; for k in 0..3 { d[k * N * N + y * N + x] = q[2 - k] as f32; } } }
    let run = || -> TractResult<Vec<Subject>> {
        let t = Tensor::from_shape(&[1, 3, N, N], &d)?; let o = net.run(tvec!(t.into()))?; let o = o[0].to_plain_array_view::<f32>()?; let v = o.as_slice().ok_or_else(|| anyhow_("shape"))?;
        let mut found = vec![]; let mut row = 0;
        for step in [8usize, 16, 32] { let n = N / step; for gy in 0..n { for gx in 0..n {
            let q = &v[row * 85..row * 85 + 85]; row += 1; if q[4] < 0.25 { continue; }
            let (mut b, mut bi) = (0.0, 0); for (i, s) in q[5..].iter().enumerate() { if *s > b { b = *s; bi = i; } }
            if q[2].exp() * step as f32 >= sw as f32 * 0.96 && q[3].exp() * step as f32 >= sh as f32 * 0.96 && b * q[4] < 0.85 { continue; } // the whole frame is never a clear find
            let kind = match bi { 0 => Kind::Person, 14 => Kind::Bird, 15..=23 => Kind::Animal, _ => continue }; let sure = b * q[4]; if sure < 0.35 { continue; }
            let s = step as f32 / r; found.push(Subject { kind, sure, x: (x0 as f32 + (q[0] + gx as f32) * s) / p.w as f32, y: (y0 as f32 + (q[1] + gy as f32) * s) / p.h as f32, w: q[2].exp() * s / p.w as f32, h: q[3].exp() * s / p.h as f32 });
        } } }
        Ok(found)
    };
    let mut l = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)) { Ok(Ok(l)) => l, Ok(Err(e)) => { crate::store::log(&format!("subjects: {e:#}")); vec![] } Err(_) => vec![] };
    l.sort_by(|a, b| b.sure.total_cmp(&a.sure)); let mut out: Vec<Subject> = vec![]; for s in l { if out.iter().all(|o| both(o, &s) < 0.45) { out.push(s); } } out
}
fn anyhow_(s: &str) -> TractError { TractError::msg(s.to_string()) }
fn both(a: &Subject, b: &Subject) -> f32 { let o = |p: f32, s: f32, q: f32, t: f32| ((p + s / 2.0).min(q + t / 2.0) - (p - s / 2.0).max(q - t / 2.0)).max(0.0); let i = o(a.x, a.w, b.x, b.w) * o(a.y, a.h, b.y, b.h); i / (a.w * a.h + b.w * b.h - i).max(1e-9) }
/// The main subject: the one the camera focused on, or else the largest clear one. Looks closely around the focus point first, because birds are often small.
pub fn main(p: &Pic, at: Option<Spot>) -> Option<Subject> {
    if p.w < 64 || p.h < 64 { return None; }
    let hit = |l: &[Subject], s: Spot| l.iter().filter(|f| (f.x - s.x).abs() <= f.w * 0.55 + s.w * 0.3 && (f.y - s.y).abs() <= f.h * 0.55 + s.h * 0.3).max_by(|a, b| a.sure.total_cmp(&b.sure)).copied();
    if let Some(s) = at {
        let c = (p.w.max(p.h) * 3 / 10).max(N).min(p.w).min(p.h); let f = |m: f32, n: usize| ((m * n as f32) as usize).saturating_sub(c / 2).min(n - c);
        let near = look(p, f(s.x, p.w), f(s.y, p.h), c, c);
        // a subject that is cut off by the edge of this part is looked at again in the whole picture
        if let Some(h) = hit(&near, s).filter(|h| h.sure >= 0.45) { if h.w * p.w as f32 <= c as f32 * 0.85 && h.h * p.h as f32 <= c as f32 * 0.85 { return Some(h); } return hit(&look(p, 0, 0, p.w, p.h), s).or(Some(h)); }
    }
    let l = look(p, 0, 0, p.w, p.h);
    at.and_then(|s| hit(&l, s)).or_else(|| l.iter().filter(|s| s.sure >= 0.45).max_by(|a, b| (a.sure * (a.w * a.h).sqrt()).total_cmp(&(b.sure * (b.w * b.h).sqrt()))).copied())
}
/// A quick look at the place where the camera focused, with a smaller network input. Nothing when it is not clear.
pub fn quick_bird(p: &Pic, at: Spot) -> Option<Subject> {
    const Q: usize = 416; static M: OnceLock<Option<crate::know::Net>> = OnceLock::new(); let net = M.get_or_init(|| crate::know::load(include_bytes!("../assets/subjects.onnx"), [1, 3, Q, Q])).as_ref()?;
    let c = (p.w.max(p.h) * 3 / 10).max(Q).min(p.w).min(p.h); let f = |m: f32, n: usize| ((m * n as f32) as usize).saturating_sub(c / 2).min(n - c); let (x, y) = (f(at.x, p.w), f(at.y, p.h)); let l = look_with::<Q>(net, p, x, y, c, c);
    let s = l.into_iter().filter(|s| s.kind == Kind::Bird && s.sure > 0.6 && (s.x - at.x).abs() <= s.w * 0.55 + at.w * 0.3 && (s.y - at.y).abs() <= s.h * 0.55 + at.h * 0.3).max_by(|a, b| a.sure.total_cmp(&b.sure))?;
    // cut off at an edge: the whole picture has to be looked at
    let (l, t, r, b) = ((s.x - s.w / 2.0) * p.w as f32 - x as f32, (s.y - s.h / 2.0) * p.h as f32 - y as f32, (s.x + s.w / 2.0) * p.w as f32 - x as f32, (s.y + s.h / 2.0) * p.h as f32 - y as f32); let (m, c) = (c as f32 * 0.015, c as f32);
    if (l < m && x > 0) || (t < m && y > 0) || (r > c - m && x + (c as usize) < p.w) || (b > c - m && y + (c as usize) < p.h) { return None; } Some(s)
}
/// A bird that `main` did not see because it is small: looks closely at all parts of the picture.
pub fn small_bird(p: &Pic, at: Option<Spot>) -> Option<Subject> {
    let m = p.w.min(p.h); if m < 200 { return None; } let bird = |l: Vec<Subject>| l.into_iter().filter(|s| s.kind == Kind::Bird).max_by(|a, b| (a.sure * (a.w * a.h).sqrt()).total_cmp(&(b.sure * (b.w * b.h).sqrt())));
    let put = |v: f32, n: usize, c: usize| ((v * n as f32) as usize).saturating_sub(c / 2).min(n - c);
    if let Some(s) = at { let c = (m / 5).max(N / 2).min(m); if let Some(b) = bird(look(p, put(s.x, p.w, c), put(s.y, p.h, c), c, c)) { return Some(b); } }
    let c = m / 2; let mut l = vec![]; for y in 0..3 { for x in 0..4 { if let Some(b) = bird(look(p, (p.w - c) * x / 3, (p.h - c) * y / 2, c, c)) { if b.sure > 0.75 { return Some(b); } l.push(b); } } } bird(l)
}
#[cfg(test)]
mod tests { #[test] fn half_numbers() { assert_eq!([super::half(0x3c00), super::half(0xc000), super::half(0x3555), super::half(0)], [1.0, -2.0, 0.33325195, 0.0]); } #[test] fn the_network_loads() { assert!(super::net().is_some()); } }
