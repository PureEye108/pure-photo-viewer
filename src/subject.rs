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
type Net = Arc<TypedRunnableModel>;
/// The numbers of the network are stored with 16 bits to save space and are widened here.
fn net() -> Option<&'static Net> {
    static M: OnceLock<Option<Net>> = OnceLock::new();
    M.get_or_init(|| {
        let make = || -> TractResult<Net> {
            use tract_onnx::{pb::tensor_proto::DataType as T, prelude::*};
            let o = tract_onnx::onnx(); let mut p = o.proto_model_for_read(&mut std::io::Cursor::new(&include_bytes!("../assets/subjects.onnx")[..]))?;
            if let Some(g) = &mut p.graph { for t in &mut g.initializer { if t.data_type == T::Float16 as i32 { t.raw_data = t.raw_data.chunks_exact(2).flat_map(|b| half(u16::from_le_bytes([b[0], b[1]])).to_le_bytes()).collect(); t.data_type = T::Float as i32; } } }
            o.model_for_proto_model(&p)?.with_input_fact(0, f32::fact([1, 3, N, N]).into())?.into_optimized()?.into_runnable()
        };
        match std::panic::catch_unwind(make) { Ok(Ok(m)) => Some(m), Ok(Err(e)) => { crate::store::log(&format!("subjects: {e:#}")); None } Err(_) => None }
    }).as_ref()
}
fn half(b: u16) -> f32 {
    let (s, e, m) = ((b >> 15) as u32, (b >> 10 & 31) as u32, (b & 1023) as u32);
    match e { 0 => (m as f32) * 2f32.powi(-24) * if s == 1 { -1.0 } else { 1.0 }, 31 => f32::from_bits(s << 31 | 0x7f80_0000 | m << 13), _ => f32::from_bits(s << 31 | (e + 112) << 23 | m << 13) }
}
/// Looks at a part of the picture (in pixels).
fn look(p: &Pic, x0: usize, y0: usize, w: usize, h: usize) -> Vec<Subject> {
    let Some(net) = net() else { return vec![] };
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
#[cfg(test)]
mod tests { #[test] fn half_numbers() { assert_eq!([super::half(0x3c00), super::half(0xc000), super::half(0x3555), super::half(0)], [1.0, -2.0, 0.33325195, 0.0]); } #[test] fn the_network_loads() { assert!(super::net().is_some()); } }
